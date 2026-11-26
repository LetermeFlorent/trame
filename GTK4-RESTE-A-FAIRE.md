# GTK4 : état d'avancement et reste à faire

Branche : `gtk` (la ligne GNOME ; `master` reste la ligne Windows et classique). Le plan complet, avec l'architecture, la correspondance des widgets et les jalons, est dans [`GTK4-PLAN.md`](GTK4-PLAN.md). Ce fichier dit où en est le travail et ce qu'il reste.

**Rien n'est encore livré aux utilisateurs.** Les paquets de release restent en interface classique (winit/wgpu) jusqu'au jalon M9.

**Approche native.** La fenêtre GTK est une vraie application GNOME : `adw::ApplicationWindow`, `ToolbarView`, `HeaderBar` avec menu principal, `OverlaySplitView` pour la barre latérale, `TabBar` et `TabView` par pane, `PopoverMenu` construits depuis `gio::Menu` et `GAction`, `AlertDialog`, `Dialog`, `PreferencesDialog`, `Toast` et `Banner`. Plus aucun chrome dessiné à la main, plus de palette trame dans le chrome. Seul le terminal reste un widget maison (`TermView`). Le code est dans `src/gnome/`.

**Versions minimales.** `gtk4` 4.18 (feature `v4_18`) et `libadwaita` 1.7 (feature `v1_7`) dans `Cargo.toml`. Les distributions plus anciennes (Ubuntu 22.04 et 24.04, Debian 12) ne compilent pas la build GNOME : elles gardent la build classique (`--no-default-features`).

## Fait

| Jalon | État | Commits |
|---|---|---|
| **M1** : fenêtre GTK4/libadwaita avec un terminal | Fait. CI verte sur les 3 OS | `f3e2cc7` |
| **M2** : coutures neutres | Fait. Relu, CI verte | `765c605` → `f1e5b09` |
| **M3** : extraction de `Desk` | 7 étapes sur 8 faites, voir ci-dessous | `c48aac8` → `62f61a7` |
| **M4 à M8** : chrome natif libadwaita | Fait sur la branche `gtk` : fenêtre, barre latérale, onglets et splits, menus contextuels, dialogues d'édition, SSH, confirmations, réglages, raccourcis, glisser-déposer. Chaque dialogue ou menu est vérifié par capture d'écran headless dans Debian (gtk4 4.18, libadwaita 1.7) | branche `gtk` |

### Détail de M1

Ce que M1 a livré :

- `src/gnome/` : `adw::Application`, `ApplicationWindow`, `HeaderBar` et `TermView`, un widget GTK maison dessiné avec Pango.
- Le thème clair ou sombre suit `StyleManager` en direct.
- Le clavier passe par `IMMulticontext`. Ctrl+Shift+V colle.
- La fenêtre se redimensionne avec le terminal.
- `TRAME_UI=classic` relance l'ancienne interface. `--no-default-features` retire GTK de la compilation.
- La version GTK n'écrit jamais dans le dossier d'état, pour ne pas abîmer les sessions de la version classique.

### Détail de M2

Les coutures posées en M2 :

- `trame::display`
- `trame::host` : persist, door, power, update, pending, quit. Les tests sont dans `tests/host/`.
- `Sessions` est construit à partir d'un `Notifier`.
- `UserEvent<K>` et `WindowKey(u32)`.
- Les méthodes reçoivent `exiting: bool` au lieu de `&ActiveEventLoop`.

### Détail de M3 (en cours)

Le contrôleur par fenêtre `trame::desk::Desk` (`src/desk/`) est neutre : ni winit, ni wgpu, ni ui. Ses méthodes renvoient une liste ordonnée d'`Effect`, que `Running::apply` exécute côté winit. Les tests sont dans `tests/desk/`.

1. Fait. `Sessions` déplacé dans `trame::desk::sessions`, le `LinkCache` reste dans `Running`.
2. Fait. Squelette de `Desk`, `Effect`, `Effects`, `Outcome`. Quit, update et restarts sont dans `Desk`.
3. Fait. Préférences (store/apply) et hôtes SSH (store/forget).
4. Fait. Onglets : ouvrir, démarrer, fermer, fin du shell, shells différés, dossier, SSH.
5. Fait. Commandes clavier, écriture dans l'onglet actif, transfert d'onglets et d'instances entre fenêtres.
6. Fait. Validation des éditions : nom, couleur, emblème, icône, couleurs perso, dossier, hôte.
7. Fait. Sauvegarde et restauration, fermeture avec confirmation (`Closing`, `Question`), confirmation de collage (`62f61a7`).
   - Attention : cette étape compile, passe clippy sur les 3 OS, passe les 1106 tests et le smoke test, mais **elle n'a pas encore été relue**.
8. À faire : partie système de `Desk` :
   - `src/desk/system.rs` : `tick`, `sync_rest`, `set_appearance`, `rests`, `hidden`.
   - `src/desk/output.rs` : `output(id, Seen)`, avec les réponses aux mots de passe SSH, plus `Effect::Clipboard(String)` pour OSC 52 et `Effect::Notify { title, body }` pour OSC 9/777.
   - `src/desk/deadline.rs` : `next_deadline`, le minimum de save, transcripts, secrets, redial et power, évalués dans cet ordre.
   - `Running` ne doit plus garder que l'état de vue plus `desk`.
   - Test garde-fou `tests/desk/neutral.rs` : aucun import winit, wgpu, arboard, ui, render, text, gtk ou adw dans `src/desk`, et 150 lignes au plus par fichier dans `src/desk` et `src/app/running`.

**Avant de passer à M4** : relire tout M3 (`git diff f1e5b09..HEAD`). Points à vérifier :
- comportement identique sur Windows et macOS ;
- ordre des effets ;
- fichiers de 150 lignes au plus ;
- pas de logique neutre restée dans `Running`.

## Reste à faire

| Jalon | Contenu | Terminé quand |
|---|---|---|
| **M3** | Étape 8 ci-dessus, puis relecture de M3 | UI winit inchangée sur les 3 OS, fichiers de 150 lignes max, clippy propre |
| **M4** | Fait en natif : `adw::TabView`/`TabBar` par pane, `Paned` depuis `Node`, registre `SessionId` → vue, `GAction` par `Command` + accélérateurs depuis `Keymap`, `adw::SplitButton` pour le nouvel onglet | Ouvrir, fermer, splitter, changer de pane et tous les raccourcis fonctionnent |
| **M5** | Barre latérale native (`adw::OverlaySplitView` + `ListBox .navigation-sidebar`), `Stack` par instance, `claim`/`load`/saver sur l'horloge glib, transcripts, `door` et `fleet`, page de chargement. **C'est à partir d'ici que GTK écrit le dossier d'état** | Quitter et relancer restaure tout ; un 2e lancement ouvre une fenêtre dans le processus existant |
| **M6** | Parité du terminal : sélection et copie (Ctrl+Shift+C), souris, molette, barre de défilement, liens, boîtes et soulignés, caractères larges, dépôt de fichiers, confirmation de collage, OSC 52, `gio::Notification`, `CellPainter` partagé | tmux, nvim, mc et Powerline s'affichent correctement |
| **M7** | Fait en natif : menus contextuels `PopoverMenu` (clic droit, appui long, touche Menu, Maj+F10), `adw::AlertDialog` de renommage, `adw::Dialog` de couleur et d'icône, `FileDialog`, dialogue SSH (`adw::EntryRow`, `PasswordEntryRow`), carte hors ligne en `adw::StatusPage`, DnD natif de `TabView`, `Toast` et `Banner` | Chaque menu, fermeture et dépôt de l'UI winit a son équivalent |
| **M8** | Fait en natif : `adw::PreferencesDialog` (7 pages via `Desk`, `SwitchRow`, `SpinRow`, `ComboRow`, `EntryRow`), Connexions, Raccourcis avec capture de touche | Chaque préférence prend effet en direct et est persistée |
| **M9** | Packaging et release, voir ci-dessous. Les jobs GNOME tournent dans un conteneur `fedora:latest` (ou sur Ubuntu 25.04 et plus), libadwaita 1.7 au minimum | Un tag produit des `.deb`/`.rpm` GTK installables, plus un `.deb` classique pour 22.04 |
| **M10** | Type de touche neutre `input::{Key, NamedKey, Mods}`, `custom-ui` optionnel | Le binaire Linux ne lie plus winit ni wgpu |
| **M11** | Performances : `TextNode`, table ASCII, cache de lignes, échelles fractionnaires. Retrait de `TRAME_UI=classic` | Débit à moins de 10 % de la version classique, 0 % de CPU au repos |

## Points à ne pas oublier

À garder en tête pour la suite :

- Séparation des branches : `gtk` porte l'interface GNOME, `master` reste la ligne Windows et classique. Une éventuelle branche KDE viendra plus tard, hors de ce travail.
- `release.yml` reste classique : ses jobs Linux tournent sur ubuntu-22.04 avec `--no-default-features` : GTK 4.6 et libadwaita 1.1 y sont trop vieux, et même 24.04 (GTK 4.14, libadwaita 1.5) est sous le minimum 4.18 / 1.7. Pour livrer la build GNOME (M9), il faudra construire dans un conteneur `fedora:latest` ou sur une image avec libadwaita 1.7 au moins.
- `ci.yml` : Windows et macOS sont inchangés. Le job `linux-gnome` tourne dans un conteneur `fedora:latest` (`gtk4-devel`, `libadwaita-devel`, vérifiés à 4.18 et 1.7 avant la compilation) avec fmt, clippy et tests sur les fonctionnalités par défaut. Le job `linux-classic` reste sur ubuntu-22.04 avec `--no-default-features`.
- API publique élargie en M2 : beaucoup d'éléments internes de `trame::host::update` sont devenus `pub` (marqués `#[doc(hidden)]`) pour que les tests de `tests/host/` les atteignent.
- Fichiers encore trop longs : `src/app/fleet.rs` et quelques autres dépassaient déjà 150 lignes avant le refactor.
- Ctrl+Shift+C n'existe pas encore sous GTK, faute de sélection. Il arrive en M6.
- La CI ne se déclenche que sur `master` ou sur une PR. Pour la lancer sur la branche :

```bash
gh workflow run ci.yml --ref gtk
```

## Compiler en local (Fedora)

```bash
sudo dnf install gtk4-devel libadwaita-devel
```

Il faut gtk4 4.18 et libadwaita 1.7 au minimum (Fedora 42 et plus).

```bash
cargo run
```

```bash
TRAME_UI=classic cargo run
```

`cargo clippy --all-targets -- -D warnings` doit passer avec et sans `--no-default-features`.
