//! La finestra: all'inizio i dischi e la cartella Home, poi la misura, poi il risultato
//! cartella per cartella.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};

use crate::scansione::{Albero, Avanzamento, misura};
use crate::testi::{Testo, con, lingua, numero, spazio, t};

pub const APP_ID: &str = "io.github.andreae75.Scandaglio";
/// Oltre queste sottocartelle, le altre si dicono solo in numero.
const CARTELLE_MOSTRATE: usize = 500;

thread_local! {
    static APERTA: RefCell<Option<Rc<Finestra>>> = const { RefCell::new(None) };
}

pub struct Finestra {
    pub finestra: gtk::ApplicationWindow,
    pila: gtk::Stack,
    titolo: gtk::Label,
    sotto: gtk::Label,
    indietro: gtk::Button,
    rimisura: gtk::Button,
    mostra: gtk::Button,
    luoghi: gtk::ListBox,
    lista: gtk::ListBox,
    avviso: gtk::Label,
    conto: gtk::Label,
    dove: gtk::Label,
    albero: RefCell<Option<Albero>>,
    attuale: Cell<usize>,
    /// La cartella di ogni riga dell'elenco: le righe dei file non ne hanno.
    righe: RefCell<Vec<Option<usize>>>,
    /// I luoghi della pagina iniziale, nell'ordine delle righe.
    percorsi: RefCell<Vec<PathBuf>>,
    lavoro: RefCell<Option<Arc<Avanzamento>>>,
}

/// La finestra già aperta, o una nuova.
pub fn di(app: &gtk::Application) -> Rc<Finestra> {
    if let Some(f) = APERTA.with(|a| a.borrow().clone()) {
        return f;
    }
    let f = nuova(app);
    APERTA.with(|a| *a.borrow_mut() = Some(f.clone()));
    f
}

fn bottone(icona: &str, aiuto: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name(icona);
    b.set_tooltip_text(Some(aiuto));
    b
}

fn piccola(testo: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(testo));
    l.add_css_class("dim-label");
    l.add_css_class("caption");
    l.set_xalign(0.0);
    l
}

fn barra(frazione: f64) -> gtk::LevelBar {
    let b = gtk::LevelBar::for_interval(0.0, 1.0);
    for o in [gtk::LEVEL_BAR_OFFSET_LOW, gtk::LEVEL_BAR_OFFSET_HIGH, gtk::LEVEL_BAR_OFFSET_FULL] {
        b.remove_offset_value(Some(o));
    }
    b.set_value(frazione.clamp(0.0, 1.0));
    b.add_css_class("ruggine");
    b
}

fn stile() {
    if let Some(schermo) = gdk::Display::default() {
        let css = gtk::CssProvider::new();
        css.load_from_string("levelbar.ruggine block.filled { background-color: #d0602a; }");
        gtk::style_context_add_provider_for_display(&schermo, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

fn nuova(app: &gtk::Application) -> Rc<Finestra> {
    stile();
    // La barra del titolo.
    let titolo = gtk::Label::new(Some("Scandaglio"));
    titolo.add_css_class("title");
    let sotto = gtk::Label::new(None);
    sotto.add_css_class("subtitle");
    sotto.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    sotto.set_visible(false);
    let titoli = gtk::Box::new(gtk::Orientation::Vertical, 0);
    titoli.set_valign(gtk::Align::Center);
    titoli.append(&titolo);
    titoli.append(&sotto);
    let intestazione = gtk::HeaderBar::new();
    intestazione.set_title_widget(Some(&titoli));
    let indietro = bottone("go-previous-symbolic", t(Testo::Indietro));
    let apri = bottone("folder-open-symbolic", t(Testo::ScegliCartella));
    let rimisura = bottone("view-refresh-symbolic", t(Testo::Rimisura));
    let mostra = bottone("system-file-manager-symbolic", t(Testo::MostraNelGestore));
    intestazione.pack_start(&indietro);
    intestazione.pack_start(&apri);
    intestazione.pack_end(&mostra);
    intestazione.pack_end(&rimisura);

    // La pagina iniziale: dischi e Home.
    let inizio = gtk::Box::new(gtk::Orientation::Vertical, 12);
    inizio.set_margin_top(24);
    inizio.set_margin_bottom(24);
    inizio.set_margin_start(24);
    inizio.set_margin_end(24);
    let domanda = gtk::Label::new(Some(t(Testo::CosaMisuri)));
    domanda.add_css_class("title-2");
    domanda.set_xalign(0.0);
    let spiega = gtk::Label::new(Some(t(Testo::Spiegazione)));
    spiega.set_xalign(0.0);
    spiega.set_wrap(true);
    spiega.add_css_class("dim-label");
    let luoghi = gtk::ListBox::new();
    luoghi.add_css_class("boxed-list");
    luoghi.set_selection_mode(gtk::SelectionMode::None);
    let scegli = gtk::Button::with_label(t(Testo::ScegliCartella));
    scegli.set_halign(gtk::Align::Start);
    inizio.append(&domanda);
    inizio.append(&spiega);
    inizio.append(&luoghi);
    inizio.append(&scegli);
    let scorri_inizio = gtk::ScrolledWindow::new();
    scorri_inizio.set_child(Some(&inizio));
    scorri_inizio.set_hscrollbar_policy(gtk::PolicyType::Never);

    // La misura in corso.
    let attesa = gtk::Box::new(gtk::Orientation::Vertical, 12);
    attesa.set_valign(gtk::Align::Center);
    attesa.set_halign(gtk::Align::Center);
    attesa.set_margin_start(24);
    attesa.set_margin_end(24);
    let giro = gtk::Spinner::new();
    giro.set_size_request(32, 32);
    giro.start();
    let misuro = gtk::Label::new(Some(t(Testo::Misuro)));
    misuro.add_css_class("title-3");
    let conto = gtk::Label::new(None);
    conto.add_css_class("numeric");
    let dove = piccola("");
    dove.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
    dove.set_max_width_chars(60);
    dove.set_xalign(0.5);
    let annulla = gtk::Button::with_label(t(Testo::Annulla));
    annulla.set_halign(gtk::Align::Center);
    for w in [giro.upcast_ref::<gtk::Widget>(), misuro.upcast_ref(), conto.upcast_ref(), dove.upcast_ref(), annulla.upcast_ref()] {
        attesa.append(w);
    }

    // Il risultato.
    let lista = gtk::ListBox::new();
    lista.add_css_class("navigation-sidebar");
    let avviso = piccola("");
    avviso.set_wrap(true);
    avviso.set_margin_start(12);
    avviso.set_margin_end(12);
    avviso.set_margin_bottom(8);
    avviso.set_visible(false);
    let scorri = gtk::ScrolledWindow::new();
    scorri.set_child(Some(&lista));
    scorri.set_vexpand(true);
    scorri.set_hscrollbar_policy(gtk::PolicyType::Never);
    let risultato = gtk::Box::new(gtk::Orientation::Vertical, 0);
    risultato.append(&scorri);
    risultato.append(&avviso);

    let pila = gtk::Stack::new();
    pila.add_named(&scorri_inizio, Some("inizio"));
    pila.add_named(&attesa, Some("misura"));
    pila.add_named(&risultato, Some("risultato"));

    let finestra = gtk::ApplicationWindow::builder()
        .application(app)
        .title("Scandaglio")
        .default_width(720)
        .default_height(560)
        .child(&pila)
        .build();
    finestra.set_titlebar(Some(&intestazione));

    let f = Rc::new(Finestra {
        finestra,
        pila,
        titolo,
        sotto,
        indietro: indietro.clone(),
        rimisura: rimisura.clone(),
        mostra: mostra.clone(),
        luoghi: luoghi.clone(),
        lista: lista.clone(),
        avviso,
        conto,
        dove,
        albero: RefCell::new(None),
        attuale: Cell::new(0),
        righe: RefCell::new(Vec::new()),
        percorsi: RefCell::new(Vec::new()),
        lavoro: RefCell::new(None),
    });

    let d = Rc::downgrade(&f);
    indietro.connect_clicked(move |_| {
        if let Some(f) = d.upgrade() {
            f.su();
        }
    });
    let d = Rc::downgrade(&f);
    apri.connect_clicked(move |_| {
        if let Some(f) = d.upgrade() {
            f.scegli();
        }
    });
    let d = Rc::downgrade(&f);
    scegli.connect_clicked(move |_| {
        if let Some(f) = d.upgrade() {
            f.scegli();
        }
    });
    let d = Rc::downgrade(&f);
    rimisura.connect_clicked(move |_| {
        if let Some(f) = d.upgrade() {
            f.di_nuovo();
        }
    });
    let d = Rc::downgrade(&f);
    mostra.connect_clicked(move |_| {
        if let Some(f) = d.upgrade() {
            f.nel_gestore();
        }
    });
    let d = Rc::downgrade(&f);
    annulla.connect_clicked(move |_| {
        if let Some(f) = d.upgrade() {
            f.ferma();
        }
    });
    let d = Rc::downgrade(&f);
    luoghi.connect_row_activated(move |_, riga| {
        let Some(f) = d.upgrade() else { return };
        let p = f.percorsi.borrow().get(riga.index() as usize).cloned();
        if let Some(p) = p {
            f.misura(&p);
        }
    });
    let d = Rc::downgrade(&f);
    lista.connect_row_activated(move |_, riga| {
        let Some(f) = d.upgrade() else { return };
        let n = f.righe.borrow().get(riga.index() as usize).copied().flatten();
        if let Some(n) = n {
            f.mostra(n);
        }
    });

    // I tasti.
    let tasti = gtk::EventControllerKey::new();
    tasti.set_propagation_phase(gtk::PropagationPhase::Capture);
    let d = Rc::downgrade(&f);
    tasti.connect_key_pressed(move |_, tasto, _, mod_| {
        let Some(f) = d.upgrade() else { return glib::Propagation::Proceed };
        let ctrl = mod_.contains(gdk::ModifierType::CONTROL_MASK);
        let alt = mod_.contains(gdk::ModifierType::ALT_MASK);
        use gdk::Key;
        match tasto {
            Key::o | Key::O if ctrl => f.scegli(),
            Key::w | Key::W | Key::q | Key::Q if ctrl => f.finestra.close(),
            Key::F5 => f.di_nuovo(),
            Key::Escape if f.misurando() => f.ferma(),
            Key::BackSpace => f.su(),
            Key::Left if alt => f.su(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    f.finestra.add_controller(tasti);

    // Una cartella trascinata sulla finestra si misura.
    let trascina = gtk::DropTarget::new(gdk::FileList::static_type(), gdk::DragAction::COPY);
    let d = Rc::downgrade(&f);
    trascina.connect_drop(move |_, valore, _, _| {
        let Some(f) = d.upgrade() else { return false };
        let Ok(elenco) = valore.get::<gdk::FileList>() else { return false };
        match elenco.files().first().and_then(|x| x.path()).filter(|p| p.is_dir()) {
            Some(p) => {
                f.misura(&p);
                true
            }
            None => false,
        }
    });
    f.finestra.add_controller(trascina);

    let d = Rc::downgrade(&f);
    f.finestra.connect_close_request(move |_| {
        if let Some(f) = d.upgrade() {
            f.ferma();
        }
        APERTA.with(|a| *a.borrow_mut() = None);
        glib::Propagation::Proceed
    });

    f.inizio();
    f.finestra.present();
    f
}

/// Un disco montato o la Home: dove sta, come si chiama, e lo spazio (totale, libero).
struct Luogo {
    percorso: PathBuf,
    nome: String,
    icona: &'static str,
}

/// I dischi veri montati (niente sistema virtuale, niente cartelle montate una seconda volta).
fn dischi() -> Vec<Luogo> {
    const TIPI: &[&str] = &["ext2", "ext3", "ext4", "btrfs", "xfs", "f2fs", "zfs", "ntfs", "ntfs3", "fuseblk", "exfat", "vfat"];
    let Ok(testo) = std::fs::read_to_string("/proc/self/mountinfo") else { return Vec::new() };
    let mut visti = std::collections::HashSet::new();
    let mut fuori = Vec::new();
    for riga in testo.lines() {
        let Some((prima, dopo)) = riga.split_once(" - ") else { continue };
        let campi: Vec<&str> = prima.split(' ').collect();
        let tipo = dopo.split(' ').next().unwrap_or("");
        if campi.len() < 5 || !TIPI.contains(&tipo) || campi[3] != "/" {
            continue;
        }
        // Gli spazi nei nomi sono scritti \040.
        let dove = campi[4].replace("\\040", " ");
        let buono = dove == "/" || ["/mnt/", "/media/", "/run/media/"].iter().any(|p| dove.starts_with(p));
        if !buono || !visti.insert(campi[2].to_string()) {
            continue;
        }
        let nome = if dove == "/" {
            "/".to_string()
        } else {
            Path::new(&dove).file_name().map_or(dove.clone(), |n| n.to_string_lossy().into_owned())
        };
        fuori.push(Luogo { percorso: PathBuf::from(&dove), nome, icona: "drive-harddisk-symbolic" });
    }
    fuori.sort_by(|a, b| a.percorso.cmp(&b.percorso));
    fuori
}

fn totale_e_libero(p: &Path) -> Option<(u64, u64)> {
    let info = gio::File::for_path(p)
        .query_filesystem_info("filesystem::size,filesystem::free", gio::Cancellable::NONE)
        .ok()?;
    Some((
        info.attribute_uint64(gio::FILE_ATTRIBUTE_FILESYSTEM_SIZE),
        info.attribute_uint64(gio::FILE_ATTRIBUTE_FILESYSTEM_FREE),
    ))
}

impl Finestra {
    fn misurando(&self) -> bool {
        self.lavoro.borrow().is_some()
    }

    fn intestazione(&self, titolo: &str, sotto: Option<&str>) {
        self.titolo.set_text(titolo);
        self.sotto.set_text(sotto.unwrap_or(""));
        self.sotto.set_visible(sotto.is_some());
    }

    /// La pagina iniziale.
    fn inizio(&self) {
        let l = lingua();
        self.intestazione("Scandaglio", None);
        self.indietro.set_sensitive(false);
        self.rimisura.set_sensitive(false);
        self.mostra.set_sensitive(false);
        self.luoghi.remove_all();
        let mut luoghi = vec![Luogo {
            percorso: glib::home_dir(),
            nome: t(Testo::Casa).to_string(),
            icona: "user-home-symbolic",
        }];
        luoghi.extend(dischi());
        let mut percorsi = Vec::new();
        for luogo in luoghi {
            let riga = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            riga.set_margin_top(8);
            riga.set_margin_bottom(8);
            riga.set_margin_start(12);
            riga.set_margin_end(12);
            let icona = gtk::Image::from_icon_name(luogo.icona);
            icona.set_pixel_size(32);
            let testi = gtk::Box::new(gtk::Orientation::Vertical, 3);
            testi.set_hexpand(true);
            let nome = gtk::Label::new(Some(&luogo.nome));
            nome.add_css_class("heading");
            nome.set_xalign(0.0);
            testi.append(&nome);
            testi.append(&piccola(&luogo.percorso.display().to_string()));
            if let Some((totale, libero)) = totale_e_libero(&luogo.percorso).filter(|(t, _)| *t > 0) {
                testi.append(&barra(1.0 - libero as f64 / totale as f64));
                testi.append(&piccola(&con(Testo::Liberi, &[&spazio(libero, l), &spazio(totale, l)])));
            }
            riga.append(&icona);
            riga.append(&testi);
            riga.append(&gtk::Image::from_icon_name("go-next-symbolic"));
            self.luoghi.append(&riga);
            percorsi.push(luogo.percorso);
        }
        *self.percorsi.borrow_mut() = percorsi;
        self.pila.set_visible_child_name("inizio");
    }

    fn scegli(self: &Rc<Self>) {
        if self.misurando() {
            return;
        }
        let dialogo = gtk::FileDialog::new();
        dialogo.set_title(t(Testo::ScegliCartella));
        dialogo.set_accept_label(Some(t(Testo::Scegli)));
        let d = Rc::downgrade(self);
        dialogo.select_folder(Some(&self.finestra), gio::Cancellable::NONE, move |esito| {
            if let (Some(f), Ok(cartella)) = (d.upgrade(), esito) {
                if let Some(p) = cartella.path() {
                    f.misura(&p);
                }
            }
        });
    }

    /// Misura `radice` in un altro thread; al termine mostra la cartella `poi`, se c'è ancora.
    pub fn misura(self: &Rc<Self>, radice: &Path) {
        self.misura_e_vai(radice, None);
    }

    fn misura_e_vai(self: &Rc<Self>, radice: &Path, poi: Option<PathBuf>) {
        if self.misurando() {
            return;
        }
        let l = lingua();
        let a = Arc::new(Avanzamento::default());
        *self.lavoro.borrow_mut() = Some(a.clone());
        self.intestazione(t(Testo::Misuro), Some(&radice.display().to_string()));
        self.indietro.set_sensitive(false);
        self.rimisura.set_sensitive(false);
        self.mostra.set_sensitive(false);
        self.conto.set_text("");
        self.dove.set_text("");
        self.pila.set_visible_child_name("misura");
        let radice = radice.to_path_buf();
        let lavoro: JoinHandle<Option<Albero>> = {
            let a = a.clone();
            let radice = radice.clone();
            std::thread::spawn(move || misura(&radice, &a))
        };
        let lavoro = RefCell::new(Some(lavoro));
        let d = Rc::downgrade(self);
        glib::timeout_add_local(Duration::from_millis(150), move || {
            let Some(f) = d.upgrade() else { return glib::ControlFlow::Break };
            let file = a.file.load(Ordering::Relaxed);
            f.conto.set_text(&format!(
                "{} · {}",
                con(Testo::File, &[&numero(file, l)]),
                spazio(a.spazio.load(Ordering::Relaxed), l)
            ));
            if let Ok(dove) = a.dove.lock() {
                f.dove.set_text(&dove.display().to_string());
            }
            if !lavoro.borrow().as_ref().is_some_and(|h| h.is_finished()) {
                return glib::ControlFlow::Continue;
            }
            let fatto = lavoro.borrow_mut().take().and_then(|h| h.join().ok()).flatten();
            *f.lavoro.borrow_mut() = None;
            match fatto {
                Some(albero) => {
                    let n = poi.as_ref().and_then(|p| cerca(&albero, p)).unwrap_or(0);
                    *f.albero.borrow_mut() = Some(albero);
                    f.mostra(n);
                }
                // Annullata: si torna dov'eravamo.
                None => match f.albero.borrow().is_some() {
                    true => {
                        let n = f.attuale.get();
                        glib::idle_add_local_once({
                            let f = f.clone();
                            move || f.mostra(n)
                        });
                    }
                    false => f.inizio(),
                },
            }
            glib::ControlFlow::Break
        });
    }

    fn ferma(&self) {
        if let Some(a) = self.lavoro.borrow().as_ref() {
            a.annulla.store(true, Ordering::Relaxed);
        }
    }

    /// Misura di nuovo dalla stessa partenza e torna alla cartella che si guardava.
    fn di_nuovo(self: &Rc<Self>) {
        let Some((radice, qui)) = self
            .albero
            .borrow()
            .as_ref()
            .map(|a| (a.radice.clone(), a.percorso(self.attuale.get())))
        else {
            return;
        };
        self.misura_e_vai(&radice, Some(qui));
    }

    /// Una cartella più su; dalla cartella di partenza, la pagina iniziale.
    fn su(&self) {
        if self.misurando() {
            return;
        }
        let padre = self.albero.borrow().as_ref().and_then(|a| a.cartelle[self.attuale.get()].padre);
        match padre {
            Some(p) => self.mostra(p),
            None if self.pila.visible_child_name().as_deref() == Some("risultato") => {
                *self.albero.borrow_mut() = None;
                self.inizio();
            }
            None => {}
        }
    }

    fn nel_gestore(&self) {
        let Some(p) = self.albero.borrow().as_ref().map(|a| a.percorso(self.attuale.get())) else { return };
        gtk::FileLauncher::new(Some(&gio::File::for_path(p))).launch(
            Some(&self.finestra),
            gio::Cancellable::NONE,
            |_| {},
        );
    }

    /// Mostra il contenuto della cartella `n`.
    fn mostra(&self, n: usize) {
        let l = lingua();
        let albero = self.albero.borrow();
        let Some(a) = albero.as_ref() else { return };
        let c = &a.cartelle[n];
        self.attuale.set(n);
        let percorso = a.percorso(n);
        let nome = if n == 0 {
            percorso.display().to_string()
        } else {
            c.nome.to_string_lossy().into_owned()
        };
        self.intestazione(
            &format!("{nome} — {}", spazio(c.spazio, l)),
            Some(&format!("{} · {}", percorso.display(), con(Testo::File, &[&numero(c.file, l)]))),
        );
        self.indietro.set_sensitive(true);
        self.rimisura.set_sensitive(true);
        self.mostra.set_sensitive(true);
        self.lista.remove_all();
        let mut righe = Vec::new();
        let totale = c.spazio.max(1) as f64;
        let fila = |icona: &str, nome: &str, quanto: u64, dettaglio: Option<String>, entra: bool| {
            let riga = gtk::Box::new(gtk::Orientation::Horizontal, 12);
            riga.set_margin_top(4);
            riga.set_margin_bottom(4);
            riga.set_margin_start(6);
            riga.set_margin_end(6);
            let icona = gtk::Image::from_icon_name(icona);
            icona.set_pixel_size(24);
            let colonna = gtk::Box::new(gtk::Orientation::Vertical, 3);
            colonna.set_hexpand(true);
            let sopra = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let etichetta = gtk::Label::new(Some(nome));
            etichetta.set_xalign(0.0);
            etichetta.set_hexpand(true);
            etichetta.set_ellipsize(gtk::pango::EllipsizeMode::Middle);
            let misura = gtk::Label::new(Some(&format!(
                "{}  {:>3.0}%",
                spazio(quanto, l),
                quanto as f64 * 100.0 / totale
            )));
            misura.add_css_class("numeric");
            sopra.append(&etichetta);
            sopra.append(&misura);
            colonna.append(&sopra);
            colonna.append(&barra(quanto as f64 / totale));
            if let Some(d) = dettaglio {
                colonna.append(&piccola(&d));
            }
            riga.append(&icona);
            riga.append(&colonna);
            let prossima = gtk::Image::from_icon_name("go-next-symbolic");
            prossima.set_opacity(if entra { 1.0 } else { 0.0 });
            riga.append(&prossima);
            let r = gtk::ListBoxRow::new();
            r.set_child(Some(&riga));
            r.set_activatable(entra);
            r
        };
        for &i in c.cartelle.iter().take(CARTELLE_MOSTRATE) {
            let s = &a.cartelle[i];
            let dettaglio = if s.altro_disco {
                t(Testo::AltroDisco).to_string()
            } else if s.illeggibile {
                t(Testo::Illeggibile).to_string()
            } else {
                con(Testo::File, &[&numero(s.file, l)])
            };
            let entra = !s.altro_disco && !s.illeggibile && (!s.cartelle.is_empty() || s.file > 0);
            self.lista.append(&fila("folder-symbolic", &s.nome.to_string_lossy(), s.spazio, Some(dettaglio), entra));
            righe.push(entra.then_some(i));
        }
        if c.cartelle.len() > CARTELLE_MOSTRATE {
            let resto = &c.cartelle[CARTELLE_MOSTRATE..];
            let quanto = resto.iter().map(|i| a.cartelle[*i].spazio).sum();
            let testo = con(Testo::AltreCartelle, &[&numero(resto.len() as u64, l)]);
            self.lista.append(&fila("folder-symbolic", &testo, quanto, None, false));
            righe.push(None);
        }
        for (nome, quanto) in &c.grandi {
            self.lista.append(&fila("text-x-generic-symbolic", &nome.to_string_lossy(), *quanto, None, false));
            righe.push(None);
        }
        if c.altri.0 > 0 {
            let testo = con(Testo::AltriFile, &[&numero(c.altri.0, l)]);
            self.lista.append(&fila("text-x-generic-symbolic", &testo, c.altri.1, None, false));
            righe.push(None);
        }
        if righe.is_empty() {
            let vuota = gtk::Label::new(Some(t(Testo::Vuota)));
            vuota.add_css_class("dim-label");
            vuota.set_margin_top(24);
            let r = gtk::ListBoxRow::new();
            r.set_child(Some(&vuota));
            r.set_activatable(false);
            self.lista.append(&r);
            righe.push(None);
        }
        *self.righe.borrow_mut() = righe;
        self.avviso.set_text(&con(Testo::Illeggibili, &[&numero(a.illeggibili, l)]));
        self.avviso.set_visible(a.illeggibili > 0);
        self.pila.set_visible_child_name("risultato");
        if let Some(prima) = self.lista.row_at_index(0) {
            prima.grab_focus();
        }
    }
}

/// La cartella dell'albero che sta in `percorso`, se c'è.
fn cerca(a: &Albero, percorso: &Path) -> Option<usize> {
    let resto = percorso.strip_prefix(&a.radice).ok()?;
    let mut n = 0;
    for pezzo in resto.components() {
        n = *a.cartelle[n].cartelle.iter().find(|i| a.cartelle[**i].nome == pezzo.as_os_str())?;
    }
    Some(n)
}
