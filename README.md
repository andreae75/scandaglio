# Scandaglio

Dice quali cartelle occupano più spazio su un disco. Si sceglie un disco o una cartella,
Scandaglio la misura fino in fondo e mostra le sottocartelle e i file più grandi, dal più
grande, ognuno con la sua barra. Un clic su una cartella ci entra, Backspace torna su.

Come le vecchie finestre «Proprietà» che contavano i file, ma per tutte le cartelle insieme.

Fa parte di **Rustbox**, una raccolta di programmini in Rust: si configura con la
[Plancia](https://github.com/andreae75/plancia), che per Scandaglio ha solo la lingua comune.
È solo per Linux (GTK4).

## Come conta

- Lo spazio è quello **davvero occupato sul disco** (i blocchi), non la lunghezza dei file:
  un file quasi vuoto conta il blocco che occupa, un file «sparso» solo la parte scritta.
- Non esce dal disco di partenza: una cartella su cui è montato un altro disco si vede, ma
  con scritto «un altro disco: non misurato».
- Un file con più nomi (hard link) si conta una volta sola. I collegamenti simbolici non si
  seguono.
- Per ogni cartella si tengono i nomi dei 30 file più grandi; gli altri si sommano in una
  riga «Altri N file». Si vedono al massimo 500 sottocartelle; le altre si sommano allo stesso
  modo.
- Le cartelle che non si possono leggere (permessi) si segnano, e in fondo un avviso dice
  quante sono: il totale allora può essere più alto.
- Le misure sono in kB, MB, GB e TB da 1000, come in GNOME.

## Comandi

| Cosa | Come |
|---|---|
| Misurare la Home o un disco | Un clic nella pagina iniziale |
| Misurare un'altra cartella | Ctrl+O, trascinarla sulla finestra, o `scandaglio <cartella>` |
| Entrare in una cartella | Clic o Invio |
| Tornare su | Backspace, Alt+← o la freccia in alto |
| Misurare di nuovo | F5 (si resta nella cartella che si guardava) |
| Fermare la misura | Esc o «Annulla» |
| Aprire la cartella nel gestore dei file | Il pulsante in alto a destra |
| Chiudere | Ctrl+W o Ctrl+Q |

## Cosa non fa

- **Non cancella niente.** Per far spazio si apre la cartella nel gestore dei file e lì si
  sposta nel Cestino quello che non serve.
- Non tiene le misure: chiuso Scandaglio, la prossima volta si misura di nuovo.
- Non guarda le condivisioni di rete nella pagina iniziale (si possono scegliere con Ctrl+O).

## Installazione

Per l'utente, in `~/.local` (niente sudo):

```sh
./installa.sh
```

Mette `scandaglio` in `~/.local/bin`, con il lanciatore e l'icona.

## Provato

Su Ubuntu 26.04 con GNOME 50. Le prove automatiche (`cargo test`) controllano le somme,
l'ordine, gli hard link, i file oltre il limite e l'annullamento. Non sono stati provati il
testo ingrandito e il lettore di schermo.

Il codice è scritto con l'aiuto dell'IA (Claude). Licenza MIT.
