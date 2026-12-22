# Bundled DX7 factory ROM and DX7II VRC cartridge banks

These twenty banks are bundled with takka-acid as CC0 1.0 Universal (public domain dedication) data: they may be
redistributed and used commercially without attribution. Eight are the Yamaha DX7 factory voice ROMs; twelve are the
Yamaha DX7II VRC voice cartridges. Credit is nevertheless given to **Yamaha Black Boxes** for hosting and organising the
archive, and to the archive pages these files came from:

- <https://yamahablackboxes.com/collection/yamaha-dx7-synthesizer/patches/>
- <https://yamahablackboxes.com/collection/yamaha-dx7ii-fd-synthesizer/patches/>

Each file was downloaded byte-for-byte from the site and is preserved here unchanged (4,104 bytes, 32 voices). The VRC
cartridge files are standard DX7-format 32-voice SysEx banks — the DX7II's own 155-byte voice format is not used by these
files, so the existing DX7 parser reads them as-is.

| File | Displayed heading | Voices | SHA-256 |
| --- | --- | ---: | --- |
| `rom1a.syx` | `Master (EU/JP)` | 32 | `91416e81d0fad931f6c7b5dc5bcfd7b7c48f5340b3753b7d3bf99f439fdd104d` |
| `rom1b.syx` | `Keyboard & Plucked` | 32 | `15c817360f56f7bd0e269575291cbfac91a45f0ee6125479abfdc4d69a560b4b` |
| `rom2a.syx` | `Orchestral & Percussive` | 32 | `5254f04b674aa872e8f09a8b5828cc5454f79495e4aa5bbba8a3cac3c606a699` |
| `rom2b.syx` | `Synth, Complex & Effects` | 32 | `1efb00f24e28df03470ebca19cadd63cb98b5f099b5e7502dd6f232ddb23af54` |
| `rom3a.syx` | `Master (US)` | 32 | `157b71a53a9881c8209bb5de57f6d9519d5f43cb7cae591c4606e7fb52ff9d86` |
| `rom3b.syx` | `Keyboard & Plucked (2)` | 32 | `0f21e5f28f0b6c77ef5cef839bb244d8946b2ee2243e88e1ba19f46c4aa85e30` |
| `rom4a.syx` | `Orchestral & Percussive (2)` | 32 | `b34f01b5ee8690e5b45351a960eed3dea2fdd72318b419303d23f07d5e411fda` |
| `rom4b.syx` | `Synth, Complex & Effects (2)` | 32 | `d4eae13570569e27894a21593a9c591a474a1b945c13c3a0a933c42dee684c0b` |
| `vrc1001_a32.syx` | `Pianos & Mallets` | 32 | `5a5ea5b37a85b5ffa850af4455d2a415108d74e63995c19646f626f4193dffb6` |
| `vrc1001_a64.syx` | `Guitars & Basses` | 32 | `2d08fa9d4a8e95a18a1e5cd192cbfc0dc26bdbdea9f9cffa73fd514692f3fad5` |
| `vrc1001_b32.syx` | `Plucked & Bells` | 32 | `6a9c06264d2e2189c00fdef5d6e284cbc71fd462f3c9d8a8efc0479cd33b01ae` |
| `vrc1001_b64.syx` | `Harps & Chimes` | 32 | `86a47e90e215657b6913658064be5ae9d25b869900605b8e3425970bf5e9cc04` |
| `vrc1002_a32.syx` | `Brass & Strings` | 32 | `94d12fd7dd9f146aa787a99c4a229b0a584223068993d555302d3921f6da41ff` |
| `vrc1002_a64.syx` | `Brass & Woodwinds` | 32 | `9d57bbb754074ee88c9df4524bab9cbec7fd376303a82b088b33b0b7736b7391` |
| `vrc1002_b32.syx` | `Flutes & Leads` | 32 | `a1f9ad73d2aa6c7106fe85cef12fb8d53bdc8a7dd9d67d4d4ec115bf5dfb5b0d` |
| `vrc1002_b64.syx` | `Strings & Orchestra` | 32 | `deaadabc033b6ab4b4b937b94f4c3840868a42f794882b6f6411819c403b4f84` |
| `vrc1003_a32.syx` | `Drums & Percussion` | 32 | `ffbbd8242f4c589cf350d3986e758ad557a52a51ed53c0bfa31f2378e5618b2e` |
| `vrc1003_a64.syx` | `Cymbals & Gongs` | 32 | `e9155994ed98e6c76c7f1020f18392003f3944588f55458f9c1ae968d202eaae` |
| `vrc1003_b32.syx` | `Taiko & Effects` | 32 | `7fd514b8ec0b088b6d84d75281e4a1a0cedb0e58b4063ac756e0a3f2cf09d71e` |
| `vrc1003_b64.syx` | `Sound Effects` | 32 | `e453c446c7d9961a362dd901617fa38d76c73beac0dc1e1f346721e550b2f1e5` |

The `(2)` suffix on the ROM headings is takka-acid's display label for the second bank sharing the site's heading; the
source files and their bytes are unchanged. The self-authored `TakkaAcid` bank is not in this folder; it lives in
`rust/crates/acid-app/src/fm_patches.rs`.
