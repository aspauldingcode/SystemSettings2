# Date & Time

Host: macOS Tahoe 26.5.1 (25F80).  
Appex: `/System/Library/ExtensionKit/Extensions/DateAndTime Extension.appex`

## Live pane (inject)

| Settings English | Public key | Tokens | Store |
| --- | --- | --- | --- |
| Set time and date automatically | `set-time-automatically` | GET `on` | admin / timed |
| Date and time | `clock` | GET | `/bin/date` |
| 24-hour time | `24-hour-time` | `on` / `off` | NSGlobalDomain `AppleICUForce24HourTime`. Unset = off (12-hour) on this US host. Inject toggle wrote `1`; restore left the key unset. |
| Set time zone automatically using your current location | `set-timezone-automatically` | GET `on` | admin / location |
| Time zone | `timezone` | GET | `/etc/localtime` → `America/Los_Angeles` |
| Closest city | — | GET only | Cupertino, CA — not shipped |

Timezone / automatic time writes need administrator authorization (`systemsetup`).

Crate write of `24-hour-time` updates `AppleICUForce24HourTime` immediately.
The open Date & Time pane keeps a stale AX switch until the pane is
reopened (inject: after `ss2 set … on` + cold open, the 24-hour switch
was `value=1`).
