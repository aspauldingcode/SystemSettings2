# Login Items & Extensions — RE notes

Host: macOS Tahoe 26.5.1 (25F80).  
`com.apple.LoginItems-Settings.extension`.

| Settings English | Public token | Store |
| --- | --- | --- |
| Open at Login | `open-at-login` | BTM `ItemRecord` `type=2` + `disposition=11` (host: Beeper Desktop) |
| App Background Activity | `background` / `background:<id>` | Same archive; Settings groups by developer or executable name |
| Items | `items` | Leaf `ItemRecord` count (not developer groups) |

Store file: `/var/db/com.apple.backgroundtaskmanagement/BackgroundItems-v16.btm`
(NSKeyedArchiver, world-readable). `sfltool dumpbtm` hung on this host —
do not call it from `get()`.

Appex talks `BTMManager` / `BTMItem` / `BTMList`
(`toggleBackgroundItem(identifier:state:)`, `isEnabled`, `setEnabled:`).
Unsigned `getItemsMatching:error:` is
`NSCocoaErrorDomain` Code=4097 (`com.apple.backgroundtaskmanagement`).
Add / Remove / background switches therefore stay GET.

Live AX (2026-09-04): Open at Login = **Beeper Desktop**; background
switches (`background-switch-*`) all **on**; Extensions is By App detail
buttons only.

Host restore: do not disable background items (GlobalProtect, nix agents,
Zoom, ollama).
