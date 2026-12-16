# Bundled DX7 factory ROM banks

These eight Yamaha DX7 factory voice banks are bundled with takka-acid as CC0 1.0 Universal (public domain dedication)
data: they may be redistributed and used commercially without attribution. Credit is nevertheless given to **Yamaha Black Boxes**
for hosting and organising the archive, and to the archive page these files came from:

<https://yamahablackboxes.com/collection/yamaha-dx7-synthesizer/patches/>

Each file was downloaded byte-for-byte from
`https://yamahablackboxes.com/patches/dx7/factory/<name>.syx` and is preserved here unchanged (4,104 bytes, 32 voices).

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

The `(2)` suffix is takka-acid's display label for the second bank with the same site heading; the source files and
their bytes are unchanged. The self-authored `TakkaAcid` bank is not in this folder; it lives in
`rust/crates/acid-app/src/fm_patches.rs`.
