//! La misura di una cartella: quanto occupa ogni sottocartella, fino in fondo.
//!
//! Si conta lo spazio davvero usato sul disco (i blocchi), non la lunghezza dei file. Non si
//! esce dal disco di partenza (le cartelle che sono altri dischi montati si saltano) e un file
//! con più nomi (hard link) si conta una volta sola. I collegamenti simbolici non si seguono.

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// Quanti file per cartella si tengono con il loro nome: gli altri si sommano.
pub const FILE_TENUTI: usize = 30;

/// Una cartella misurata.
#[derive(Debug, Default)]
pub struct Cartella {
    pub nome: OsString,
    pub padre: Option<usize>,
    /// Lo spazio di tutto quello che c'è dentro, sottocartelle comprese.
    pub spazio: u64,
    /// Quanti file ci sono dentro, sottocartelle comprese.
    pub file: u64,
    /// Le sottocartelle, dalla più grande.
    pub cartelle: Vec<usize>,
    /// I file più grandi direttamente qui, dal più grande.
    pub grandi: Vec<(OsString, u64)>,
    /// Gli altri file direttamente qui: quanti sono e quanto occupano.
    pub altri: (u64, u64),
    /// Non si è potuto leggerla (permessi).
    pub illeggibile: bool,
    /// È un altro disco montato qui: non si è entrati.
    pub altro_disco: bool,
}

/// Il risultato: le cartelle in un elenco, la prima è quella di partenza.
#[derive(Debug)]
pub struct Albero {
    pub radice: PathBuf,
    pub cartelle: Vec<Cartella>,
    /// Le cartelle che non si sono potute leggere.
    pub illeggibili: u64,
}

impl Albero {
    /// Il percorso completo di una cartella.
    pub fn percorso(&self, n: usize) -> PathBuf {
        let mut nomi = Vec::new();
        let mut c = Some(n);
        while let Some(i) = c {
            if i == 0 {
                break;
            }
            nomi.push(&self.cartelle[i].nome);
            c = self.cartelle[i].padre;
        }
        let mut p = self.radice.clone();
        for nome in nomi.into_iter().rev() {
            p.push(nome);
        }
        p
    }
}

/// A che punto è la misura, letto dalla finestra mentre si lavora.
#[derive(Default)]
pub struct Avanzamento {
    pub file: AtomicU64,
    pub spazio: AtomicU64,
    pub annulla: AtomicBool,
    pub dove: Mutex<PathBuf>,
}

/// Misura `radice`. Restituisce `None` se la si è annullata.
pub fn misura(radice: &Path, a: &Arc<Avanzamento>) -> Option<Albero> {
    let dati = fs::symlink_metadata(radice).ok();
    let disco = dati.as_ref().map(|d| d.dev());
    let mut albero = Albero { radice: radice.to_path_buf(), cartelle: Vec::new(), illeggibili: 0 };
    albero.cartelle.push(Cartella {
        nome: radice.as_os_str().to_os_string(),
        spazio: dati.as_ref().map_or(0, |d| d.blocks() * 512),
        ..Default::default()
    });
    let mut visti = HashSet::new();
    let mut lavoro = Lavoro { albero: &mut albero, visti: &mut visti, disco, a };
    lavoro.entra(0, radice)?;
    Some(albero)
}

struct Lavoro<'a> {
    albero: &'a mut Albero,
    visti: &'a mut HashSet<(u64, u64)>,
    disco: Option<u64>,
    a: &'a Avanzamento,
}

impl Lavoro<'_> {
    /// Legge la cartella `n` (che sta in `percorso`) e tutto quello che ha dentro.
    fn entra(&mut self, n: usize, percorso: &Path) -> Option<()> {
        if self.a.annulla.load(Ordering::Relaxed) {
            return None;
        }
        if let Ok(mut d) = self.a.dove.lock() {
            percorso.clone_into(&mut d);
        }
        let Ok(voci) = fs::read_dir(percorso) else {
            self.albero.cartelle[n].illeggibile = true;
            self.albero.illeggibili += 1;
            return Some(());
        };
        let mut file: Vec<(OsString, u64)> = Vec::new();
        let mut sotto = Vec::new();
        for voce in voci.flatten() {
            let Ok(dati) = voce.metadata() else { continue };
            let spazio = dati.blocks() * 512;
            if dati.is_dir() {
                let i = self.albero.cartelle.len();
                let fuori = self.disco.is_some_and(|d| d != dati.dev());
                self.albero.cartelle.push(Cartella {
                    nome: voce.file_name(),
                    padre: Some(n),
                    spazio: if fuori { 0 } else { spazio },
                    altro_disco: fuori,
                    ..Default::default()
                });
                sotto.push(i);
                if !fuori {
                    self.entra(i, &voce.path())?;
                }
            } else {
                // Un file con più nomi si conta solo la prima volta che lo si incontra.
                if dati.nlink() > 1 && !self.visti.insert((dati.dev(), dati.ino())) {
                    continue;
                }
                self.a.file.fetch_add(1, Ordering::Relaxed);
                self.a.spazio.fetch_add(spazio, Ordering::Relaxed);
                file.push((voce.file_name(), spazio));
            }
        }
        sotto.sort_by(|x, y| self.albero.cartelle[*y].spazio.cmp(&self.albero.cartelle[*x].spazio));
        file.sort_by(|x, y| y.1.cmp(&x.1));
        let (spazio_sotto, file_sotto) = sotto
            .iter()
            .map(|i| (self.albero.cartelle[*i].spazio, self.albero.cartelle[*i].file))
            .fold((0, 0), |(s, f), (s2, f2)| (s + s2, f + f2));
        let c = &mut self.albero.cartelle[n];
        c.spazio += spazio_sotto + file.iter().map(|f| f.1).sum::<u64>();
        c.file = file_sotto + file.len() as u64;
        c.cartelle = sotto;
        if file.len() > FILE_TENUTI {
            let resto = file.split_off(FILE_TENUTI);
            c.altri = (resto.len() as u64, resto.iter().map(|f| f.1).sum());
        }
        c.grandi = file;
        Some(())
    }
}

#[cfg(test)]
mod prove {
    use super::*;

    fn cartella_di_prova(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("scandaglio-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn spazio_di(p: &Path) -> u64 {
        fs::symlink_metadata(p).unwrap().blocks() * 512
    }

    #[test]
    fn somma_le_sottocartelle_e_ordina() {
        let p = cartella_di_prova("somma");
        fs::create_dir_all(p.join("piccola")).unwrap();
        fs::create_dir_all(p.join("grande/dentro")).unwrap();
        fs::write(p.join("piccola/a"), vec![1u8; 10_000]).unwrap();
        fs::write(p.join("grande/b"), vec![1u8; 100_000]).unwrap();
        fs::write(p.join("grande/dentro/c"), vec![1u8; 200_000]).unwrap();
        fs::write(p.join("sciolto"), vec![1u8; 50_000]).unwrap();
        let a = Arc::new(Avanzamento::default());
        let t = misura(&p, &a).unwrap();
        let radice = &t.cartelle[0];
        assert_eq!(radice.file, 4);
        assert_eq!(radice.cartelle.len(), 2);
        let prima = &t.cartelle[radice.cartelle[0]];
        assert_eq!(prima.nome, "grande");
        let atteso: u64 = ["grande", "grande/b", "grande/dentro", "grande/dentro/c"]
            .iter()
            .map(|n| spazio_di(&p.join(n)))
            .sum();
        assert_eq!(prima.spazio, atteso);
        assert_eq!(t.percorso(prima.cartelle[0]), p.join("grande/dentro"));
        assert_eq!(radice.grandi[0].0, "sciolto");
        assert_eq!(a.file.load(Ordering::Relaxed), 4);
        fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn un_file_con_due_nomi_si_conta_una_volta() {
        let p = cartella_di_prova("link");
        fs::write(p.join("uno"), vec![1u8; 80_000]).unwrap();
        fs::hard_link(p.join("uno"), p.join("due")).unwrap();
        std::os::unix::fs::symlink(p.join("uno"), p.join("collegamento")).unwrap();
        let t = misura(&p, &Arc::new(Avanzamento::default())).unwrap();
        // «uno» (o «due») una volta sola, più il collegamento simbolico, che non si segue.
        assert_eq!(t.cartelle[0].file, 2);
        fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn i_file_oltre_il_limite_si_sommano() {
        let p = cartella_di_prova("tanti");
        for i in 0..FILE_TENUTI + 5 {
            fs::write(p.join(format!("f{i}")), vec![1u8; 5000 + i * 10]).unwrap();
        }
        let t = misura(&p, &Arc::new(Avanzamento::default())).unwrap();
        let c = &t.cartelle[0];
        assert_eq!(c.grandi.len(), FILE_TENUTI);
        assert_eq!(c.altri.0, 5);
        assert!(c.grandi.windows(2).all(|w| w[0].1 >= w[1].1));
        fs::remove_dir_all(&p).unwrap();
    }

    #[test]
    fn annullare_ferma_la_misura() {
        let p = cartella_di_prova("annulla");
        let a = Arc::new(Avanzamento::default());
        a.annulla.store(true, Ordering::Relaxed);
        assert!(misura(&p, &a).is_none());
        fs::remove_dir_all(&p).unwrap();
    }
}
