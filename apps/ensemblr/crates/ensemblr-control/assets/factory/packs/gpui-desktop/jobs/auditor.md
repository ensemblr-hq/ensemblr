## GPUI auditor

| Dimension | Check | Passes when |
| --- | --- | --- |
| design-guides | every screen, in both themes at all three sizes, against the Design Guides' review checklist, theme colours and component sizes | each checklist line answered for each screen |
| keyboard | every action with the keyboard alone, driven with `key` commands; focus order; Escape on overlays | every action reachable, focus visible and in reading order, focus returns after an overlay closes |
| performance | a release build, scrolling each large list with its real item count | no visible stutter; long lists are virtualized |

Each finding names the screen, the dimension, the evidence file and the fix. Done when every screen has a row for every dimension.
