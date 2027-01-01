<p align="center"><img src="docs/name.png" width="420" alt="nox dictation"></p>

<p align="center">Hold a key, speak Arabic or English, let go: the words are written where you were.<br>
On your own Windows computer. No account, no internet, nothing sent anywhere.</p>

<p align="center"><a href="https://github.com/iAhmadMostafa/nox-dictation/releases/latest/download/NoxDictation-Setup.exe"><b>Download for Windows</b></a> (about 70 MB) · <a href="README.ar.md">بالعربي</a></p>

<p align="center"><img src="docs/moment.webp" width="760" alt="The orb moves with a voice, shrinks and turns while it thinks, and the sentence appears"></p>

## What it does

- **Writes what you say, anywhere.** Hold the left Alt in any program, speak, and let go. The sentence is pasted at your cursor, and copied too.
- **Understands Arabic, in its dialects, and English.** It tells which one you are speaking, and writes the English terms people say in the middle of Arabic.
- **Translate.** Two boxes: what you say or type, and under it the same in another language, among 42. Or hold the right Ctrl in any program, and what you say is written translated. A language's files are brought once (45 MB for Arabic to English) and then work with no internet. It gets simple sentences right and stumbles on slang, so read it before you send it.
- **Notes in its own window.** Press the orb, speak, and the sentences appear as you finish them, to mend, copy or save.
- **The right microphone.** It listens to the one that hears you, even when Windows prefers another. Or choose one in the settings, and try it there.
- **Change the language while you speak.** Click the orb and choose. Beside a translation, a capsule above it says from which language to which; click either side, or the arrow to swap them.
- **Arabic mixed with English.** If you mix the two in one sentence, turn this on in the settings: the English words it recognizes are written in English letters. It is off at first, and it misses many of them.
- **A mouse button as the key.** In the settings press Change, then the wheel button or one of the two at the side of the mouse. It is then kept for Nox.
- **Hands free.** Tap the key twice and speak: each sentence is written when you finish it, in its own language. One tap ends it, or eight quiet seconds.
- **Your own words.** List names and terms, and it writes them your way: `فارماكولوجي = Pharmacology`.
- **Writes recordings.** Drop a voice note, a lecture or a video on its window: mp3, m4a, wav, ogg, opus, flac, wma, mp4, webm and more. Save the words as text, or as subtitles (SRT) with their times.
- **More languages.** French, German, Spanish, Turkish, Persian, Hindi and some sixty more, 30 to 40 MB for each file.
- **Your key.** Choose another one in the settings: F8, Ctrl + Space, whatever suits you; the translation key too.
- **Arabic and English face, light and dark.**

<p align="center"><img src="docs/pages.png" width="860" alt="The window in Arabic and in English"></p>

## Light on the computer

Written from top to bottom in Rust. Measured on a laptop from 2019 (Core i7-10510U, 8 GB):

| | |
|---|---|
| The program itself | 2 MB |
| Memory while it waits | about 2 MB, and no processor |
| Memory while it writes | about 80 MB, let go twenty seconds later (about 145 MB when it translates) |
| A sentence of five seconds | written about 0.7 seconds after you let go |
| A recording of 7.5 minutes | written in about 45 seconds |

## Private

Sound is turned into words on your computer and then forgotten. Nothing you say is saved to the disk or sent. The last five sentences stay in memory, to copy again, until you close the program. The list of your own words is kept in your Windows settings, on this computer.

It follows the keyboard only to know when your key is held; it never keeps or sends what you type. It asks the internet whether there is a newer version, once a week, and you can switch that off; and it brings a language or the translation when you press the button for it. If you change windows while it writes, the words are only copied, so that they never land in the wrong place.

## Installing

1. Download [NoxDictation-Setup.exe](https://github.com/iAhmadMostafa/nox-dictation/releases/latest/download/NoxDictation-Setup.exe) and open it. Windows 10 or 11, 64 bit.
2. Windows may say it does not know this program, because it is new and not signed yet. Choose **More info**, then **Run anyway**. Each release shows the file's SHA-256, if you want to check it first.
3. Hold the left Alt and speak.

It installs for you alone and needs no administrator. To take it off: Settings, Apps, Nox Dictation, Uninstall.

## Good to know

- It can hear a word wrong, as any dictation can: read what matters before you send it.
- It writes Arabic as it is spoken in each country. Tried on speech from six: best for Egypt and Jordan, weakest for Morocco, the Emirates and Yemen.
- Switch between Arabic and English from one sentence to the next, and each is written in its own letters. An English word inside an Arabic sentence is written in Arabic letters, unless it is in your own list.
- In a program that runs as administrator, Windows does not let other programs see the key.
- Something wrong? [Tell me here](https://github.com/iAhmadMostafa/nox-dictation/issues).

## Building it

You need [Rust](https://rustup.rs) 1.90 or newer, and the five model files from [TinyASR](https://github.com/dkaraush/tinyasr/tree/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models) in one folder: `ar.tzf.gz`, `en-ru-uk.tzf.gz`, `tinylid.bin.gz`, `silero_vad.onnx.gz`, `tinypar.tpar.gz`.

```
cargo test --lib
cargo build --release --bin NoxDictation --example pack
target\release\examples\pack.exe target\release\NoxDictation.exe <folder of the models> out
```

`out` then holds the program and its setup file.

## Thanks and licence

The ear is [TinyASR](https://github.com/dkaraush/tinyasr) with its own models, the translation is [TinyTranslate](https://github.com/dkaraush/tinytranslate), and [Silero VAD](https://github.com/snakers4/silero-vad) hears where speech begins. The typeface is [Readex Pro](https://github.com/ThomasJockin/readexpro). See [NOTICES.txt](NOTICES.txt).

The code is under the [Apache License 2.0](LICENSE). The NOX name and logo are not part of that licence.
