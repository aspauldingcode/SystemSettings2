# Users & Groups — Edit Picture

Host: Tahoe 26.5.1 (25F80). Sheet is ContactsUI `CNAvatarViewController`
hosted by UsersGroups `AvatarView.swift`. Save writes `ADMUser setPicture:` /
`setPicturePath:` (`JPEGPhoto` + `Picture`).

## Live sheet (ContactsUI `Localizable.loctable` `CN_PHOTO_*`)

Sidebar (Settings English):

| Token | Label |
| --- | --- |
| `memoji` | Memoji |
| `emoji` | Emoji |
| `monogram` | Monogram |
| `camera` | Camera |
| `photos` | Photos |
| `suggestions` | Suggestions |

Memoji tabs: Memoji / Pose / Style. Stock grid is
`+[AVTAnimoji animojiNames]` in Settings order: mouse … ghost (27). First
cell is Add (new Memoji editor). Footer: Cancel / Save. Preview + zoom
slider crop into the JPEG on Save; zoom is not a separate store.

Suggestions → Classic = `/Library/User Pictures/{Animals,Flowers,Fun,Instruments,Nature,Sports}/*.heic`.

This host current picture: `/Library/User Pictures/Dendritic/profile.jpg`
(`picture-source=photos`). Restore after probes.

## Write path

| Control | Commit |
| --- | --- |
| Suggestions / Photos / Camera file | `ss2-usermgmt picture-set` → `ADMUser setPicture:` + `setPicturePath:` |
| Emoji / Monogram | rasterize glyph on `CN_PHOTO_AX_COLOR_*` then `picture-set` |
| Memoji character | catalogued; Save still needs `AVTStickerGenerator` render |

## ss2

```
ss2 set users-groups picture-suggestion animals-owl
ss2 set users-groups picture-emoji '😀,blue'
ss2 set users-groups picture-monogram '8A,purple'
ss2 set users-groups picture '/Library/User Pictures/Dendritic/profile.jpg'
ss2 get users-groups picture-gallery
```
