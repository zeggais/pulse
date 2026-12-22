# Pulse

Moniteur d’activité pour macOS, écrit en Rust. Double-clique sur Pulse.app dans le Finder ou lance `open ~/monitor/Pulse.app`.

Pulse démarre en mode sombre au premier lancement. Clique sur le soleil ou la lune à côté du bouton de pause pour changer de thème. Pulse mémorise ce choix sur ton Mac.

## Identifier un processus

1. Choisis CPU ou Mémoire pour afficher les applications les plus gourmandes en premier. Clique sur un en-tête pour changer le tri.
2. Appuie sur Espace pour figer l’affichage. La collecte continue pendant la pause.
3. Déplie une application avec le chevron. Le nombre entre parenthèses indique combien de processus elle regroupe. Les programmes hors application sont regroupés par chemin d’exécutable ou, à défaut, par nom.
4. Clique sur un processus pour retrouver son PID, son parent, son compte, sa durée et son chemin. Tu peux copier ce chemin.

Utilise ⌘F pour filtrer les processus par nom, PID, chemin ou utilisateur. Les totaux des groupes portent alors sur les seuls résultats du filtre. Les graphes conservent les mesures du Mac. Échap ferme la fiche ou efface la recherche. Les raccourcis ⌘1 à ⌘5 changent d’onglet.

## Lire les chiffres

- Pulse prend une mesure par seconde et conserve jusqu’à 15 minutes en mémoire. Survole une courbe détaillée pour lire une mesure. La durée affichée augmente avec l’historique disponible.
- Le CPU global représente l’ensemble des cœurs. Dans le tableau, 100 % représente un cœur. Une application qui en utilise plusieurs peut dépasser 100 %.
- La mémoire est exprimée en unités binaires (Mio, Gio). Pulse lit l’empreinte physique des processus accessibles. Pour les processus protégés, il utilise le CPU moyen et la mémoire résidente (RSS) fournis par `ps`. Les valeurs des groupes peuvent combiner les deux méthodes. Leur somme peut différer de la RAM utilisée par le système.
- Un tiret indique une valeur indisponible ou un PID de groupe. Les débits disque additionnent les processus accessibles. L’espace libre correspond au volume de données du Mac.
- Le total réseau additionne les interfaces dont le nom commence par `en` ou `pdp_ip`. Les tunnels figurent dans le détail pour éviter de compter deux fois le trafic VPN.

## Recompiler

Ferme Pulse avant de remplacer l’application. Depuis ce dossier, lance `./build.sh`. Le script utilise la chaîne Rust locale de `.tools` si elle est présente, sinon le Cargo du PATH. Il reconstruit le paquet et le signe localement.

Pour lancer les tests dans ce dossier avec la chaîne locale, utilise les commandes suivantes.

```sh
export CARGO_HOME="$PWD/.tools/cargo" RUSTUP_HOME="$PWD/.tools/rustup"
export PATH="$CARGO_HOME/bin:$PATH"
cargo test --release --locked
cargo clippy --release --all-targets --locked -- -D warnings
```
