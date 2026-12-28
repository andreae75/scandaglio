//! I testi nelle sei lingue di Rustbox, e i numeri scritti come si usa in ognuna.

pub use rustbox::{Lingua, lingua};

#[derive(Clone, Copy)]
pub enum Testo {
    CosaMisuri,
    Spiegazione,
    Casa,
    ScegliCartella,
    Scegli,
    Misuro,
    Annulla,
    Indietro,
    Rimisura,
    MostraNelGestore,
    AltriFile,
    AltreCartelle,
    AltroDisco,
    Illeggibile,
    Illeggibili,
    Vuota,
    Liberi,
    File,
}

pub fn t(testo: Testo) -> &'static str {
    tr(testo, lingua())
}

pub fn tr(testo: Testo, l: Lingua) -> &'static str {
    use Lingua::*;
    use Testo::*;
    let [it, en, de, es, fr, pt] = match testo {
        CosaMisuri => ["Che cosa vuoi misurare?", "What do you want to measure?", "Was möchtest du messen?", "¿Qué quieres medir?", "Que voulez-vous mesurer ?", "O que quer medir?"],
        Spiegazione => [
            "Scandaglio mostra quali cartelle occupano più spazio. Non cancella niente.",
            "Scandaglio shows which folders take up the most space. It never deletes anything.",
            "Scandaglio zeigt, welche Ordner am meisten Platz belegen. Es löscht nichts.",
            "Scandaglio muestra qué carpetas ocupan más espacio. No borra nada.",
            "Scandaglio montre quels dossiers occupent le plus de place. Il ne supprime rien.",
            "O Scandaglio mostra que pastas ocupam mais espaço. Não apaga nada.",
        ],
        Casa => ["Cartella Home", "Home folder", "Persönlicher Ordner", "Carpeta personal", "Dossier personnel", "Pasta pessoal"],
        ScegliCartella => ["Scegli una cartella (Ctrl+O)", "Choose a folder (Ctrl+O)", "Ordner wählen (Strg+O)", "Elegir una carpeta (Ctrl+O)", "Choisir un dossier (Ctrl+O)", "Escolher uma pasta (Ctrl+O)"],
        Scegli => ["Scegli", "Choose", "Wählen", "Elegir", "Choisir", "Escolher"],
        Misuro => ["Misuro…", "Measuring…", "Messe…", "Midiendo…", "Mesure…", "A medir…"],
        Annulla => ["Annulla", "Cancel", "Abbrechen", "Cancelar", "Annuler", "Cancelar"],
        Indietro => ["Indietro (Backspace)", "Back (Backspace)", "Zurück (Rücktaste)", "Atrás (Retroceso)", "Retour (Retour arrière)", "Voltar (Backspace)"],
        Rimisura => ["Misura di nuovo (F5)", "Measure again (F5)", "Neu messen (F5)", "Medir de nuevo (F5)", "Mesurer à nouveau (F5)", "Medir de novo (F5)"],
        MostraNelGestore => ["Mostra nel gestore dei file", "Show in the file manager", "Im Dateimanager zeigen", "Mostrar en el gestor de archivos", "Afficher dans le gestionnaire de fichiers", "Mostrar no gestor de ficheiros"],
        AltriFile => ["Altri {} file", "{} more files", "{} weitere Dateien", "{} archivos más", "{} autres fichiers", "Mais {} ficheiros"],
        AltreCartelle => ["Altre {} cartelle", "{} more folders", "{} weitere Ordner", "{} carpetas más", "{} autres dossiers", "Mais {} pastas"],
        AltroDisco => ["un altro disco: non misurato", "another disk: not measured", "ein anderes Laufwerk: nicht gemessen", "otro disco: sin medir", "un autre disque : non mesuré", "outro disco: não medido"],
        Illeggibile => ["non si può leggere", "cannot be read", "nicht lesbar", "no se puede leer", "illisible", "não se pode ler"],
        Illeggibili => [
            "{} cartelle non si sono potute leggere: il totale può essere più alto.",
            "{} folders could not be read: the total may be higher.",
            "{} Ordner waren nicht lesbar: die Summe kann höher sein.",
            "{} carpetas no se pudieron leer: el total puede ser mayor.",
            "{} dossiers n’ont pas pu être lus : le total peut être plus élevé.",
            "{} pastas não puderam ser lidas: o total pode ser maior.",
        ],
        Vuota => ["La cartella è vuota.", "The folder is empty.", "Der Ordner ist leer.", "La carpeta está vacía.", "Le dossier est vide.", "A pasta está vazia."],
        Liberi => ["{} liberi su {}", "{} free of {}", "{} frei von {}", "{} libres de {}", "{} libres sur {}", "{} livres de {}"],
        File => ["{} file", "{} files", "{} Dateien", "{} archivos", "{} fichiers", "{} ficheiros"],
    };
    match l {
        It => it,
        En => en,
        De => de,
        Es => es,
        Fr => fr,
        Pt => pt,
    }
}

/// Un testo con `{}` sostituiti, in ordine, dai valori.
pub fn con(testo: Testo, valori: &[&str]) -> String {
    let mut s = t(testo).to_string();
    for v in valori {
        s = s.replacen("{}", v, 1);
    }
    s
}

/// Un numero intero con il separatore delle migliaia della lingua: 12.345, 12,345, 12 345.
pub fn numero(n: u64, l: Lingua) -> String {
    let sep = match l {
        Lingua::En => ",",
        Lingua::Fr => "\u{202f}",
        _ => ".",
    };
    let cifre = n.to_string();
    let mut s = String::new();
    for (i, c) in cifre.chars().enumerate() {
        if i > 0 && (cifre.len() - i) % 3 == 0 {
            s.push_str(sep);
        }
        s.push(c);
    }
    s
}

/// Uno spazio in kB, MB, GB, TB (multipli di 1000, come GNOME), con una cifra decimale.
pub fn spazio(byte: u64, l: Lingua) -> String {
    const UNITÀ: [&str; 5] = ["B", "kB", "MB", "GB", "TB"];
    let mut v = byte as f64;
    let mut u = 0;
    while v >= 1000.0 && u < UNITÀ.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 {
        return format!("{byte} B");
    }
    let testo = format!("{v:.1}");
    let testo = if l == Lingua::En { testo } else { testo.replace('.', ",") };
    let spazio = if l == Lingua::Fr { "\u{a0}" } else { " " };
    format!("{testo}{spazio}{}", UNITÀ[u])
}

#[cfg(test)]
mod prove {
    use super::*;

    #[test]
    fn numeri_e_spazi() {
        assert_eq!(numero(1234567, Lingua::It), "1.234.567");
        assert_eq!(numero(1234567, Lingua::En), "1,234,567");
        assert_eq!(numero(999, Lingua::De), "999");
        assert_eq!(spazio(512, Lingua::It), "512 B");
        assert_eq!(spazio(1_500_000, Lingua::It), "1,5 MB");
        assert_eq!(spazio(2_340_000_000, Lingua::En), "2.3 GB");
        assert_eq!(spazio(8_000_000_000_000, Lingua::De), "8,0 TB");
    }
}
