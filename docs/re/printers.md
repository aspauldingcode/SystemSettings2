# Printers & Scanners

Status: **writable default / sharing / add / remove** on macOS Tahoe 26.5.1
(25F80). This host has no physical printers; CUPS destinations are empty until
`add`.

appex: `/System/Library/ExtensionKit/Extensions/PrinterScannerSettings.appex`  
bundle: `com.apple.Print-Scan-Settings.extension`

## Live pane (loctable)

- Default printer
- Add Printer, Scanner, or Fax…
- Remove Printer…
- Share this printer on the network
- Printer sharing is turned off (`cupsctl _share_printers`)

## Write path

Same CUPS store Print-Scan Settings commits:

| Control | Command |
| --- | --- |
| Default | `lpadmin -d <name>` |
| Add | `lpadmin -p <name> -E -v <uri> -m drv:///sample.drv/generic.ppd` |
| Remove | `lpadmin -x <name>` |
| Share one | `lpadmin -p <name> -o printer-is-shared=true\|false` |
| Sharing | `cupsctl --share-printers` / `--no-share-printers` |

Writes use `sudo -n` when the unprivileged CUPS socket refuses.

Probe: add `SS2Probe` (`file:///dev/null`) and remove it. Leave the destination
list empty if that is how the host started.

## ss2

```
ss2 set printers add SS2Probe,socket://127.0.0.1:9
ss2 set printers default SS2Probe
ss2 set printers sharing off
ss2 set printers share:SS2Probe off
ss2 set printers remove:SS2Probe run
```
