<p align="center"><picture><source media="(max-width: 600px)" srcset="docs/page/cover-phone.webp"><img src="docs/page/cover.webp" width="100%" alt="nox. Your voice, in writing. Arabic and English dictation for Windows. Light, private, offline."></picture></p>

<p align="center"><a href="https://github.com/iAhmadMostafa/nox-dictation/releases/latest/download/NoxDictation-Setup.exe"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/page/download-dark.webp"><img src="docs/page/download-light.webp" width="250" alt="Download for Windows"></picture></a></p>

<p align="center">Windows 10 or 11, about 70 MB, free · <a href="CHANGELOG.md">What’s new</a> · <a href="README.ar.md">العربية</a></p>

<p align="center">
<img src="docs/page/card-dictate.webp" width="410" alt="Dictate: hold a key in any program and speak. Let go, and it is written there.">
<img src="docs/page/card-translate.webp" width="410" alt="Translate: speak in one language, and it is written in another. 42 to choose from.">
<img src="docs/page/card-files.webp" width="410" alt="Files: drop in a voice note, a lecture or a video. Get the text, or subtitles.">
<img src="docs/page/card-private.webp" width="410" alt="Private: your voice becomes words on your own computer. It is never sent or saved.">
</p>

## Start in a minute

1. [Download the setup file](https://github.com/iAhmadMostafa/nox-dictation/releases/latest/download/NoxDictation-Setup.exe) and open it. It installs for you alone and needs no administrator.
2. Windows may say it does not know this program, because it is new and not signed yet. Choose **More info**, then **Run anyway**.
3. Hold the left <kbd>Alt</kbd>, speak, and let go.

| | |
|---|---|
| Hold the left <kbd>Alt</kbd> | Write what you say |
| Hold the right <kbd>Ctrl</kbd> | Write it translated |
| Press the key twice | Keep listening, hands free |
| Click the orb | Change the language while you speak |

Any of these keys can be another one, or a button of your mouse.

## The window

<p align="center"><picture><source media="(max-width: 600px)" srcset="docs/page/window-phone.webp"><img src="docs/page/window.webp" width="100%" alt="The window: dictation, and translation from Arabic to English"></picture></p>

## Light

<p align="center"><picture><source media="(max-width: 600px)" srcset="docs/page/numbers-phone.webp"><img src="docs/page/numbers.webp" width="100%" alt="2 MB of memory while it waits. 0.7 seconds to write a five-second sentence. 45 seconds to write a 7.5-minute recording. 42 languages to translate."></picture></p>

Measured on a laptop from 2019 (Core i7-10510U, 8 GB). While it writes it takes about 80 MB, or about 145 MB when it translates, and lets go of it twenty seconds later. Written from top to bottom in Rust.

## More

<details>
<summary><b>Everything it does</b></summary>
<br>

- **Writes what you say, anywhere.** Hold the left Alt in any program, speak, and let go. The sentence is pasted at your cursor, and copied too.
- **Understands Arabic, in its dialects, and English.** It tells which one you are speaking.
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

</details>

<details>
<summary><b>What stays on your computer</b></summary>
<br>

Sound is turned into words on your computer and then forgotten. Nothing you say is saved to the disk or sent. The last five sentences stay in memory, to copy again, until you close the program. The list of your own words is kept in your Windows settings, on this computer.

It follows the keyboard only to know when your key is held; it never keeps or sends what you type. It asks the internet whether there is a newer version, once a week, and you can switch that off; and it brings a language or the translation when you press the button for it. If you change windows while it writes, the words are only copied, so that they never land in the wrong place.

</details>

<details>
<summary><b>Good to know before you rely on it</b></summary>
<br>

- It can hear a word wrong, as any dictation can: read what matters before you send it.
- It writes Arabic as it is spoken in each country. Tried on speech from six: best for Egypt and Jordan, weakest for Morocco, the Emirates and Yemen.
- Switch between Arabic and English from one sentence to the next, and each is written in its own letters. An English word inside an Arabic sentence is written in Arabic letters, unless it is in your own list or you turn on **Arabic mixed with English**.
- In a program that runs as administrator, Windows does not let other programs see the key.
- Something wrong? [Tell me here](https://github.com/iAhmadMostafa/nox-dictation/issues).
- Each release shows the setup file’s SHA-256, if you want to check it first. To remove the program: Settings, Apps, Nox Dictation, Uninstall.

</details>

<details>
<summary><b>Build it yourself</b></summary>
<br>

You need [Rust](https://rustup.rs) 1.90 or newer, and the five model files from [TinyASR](https://github.com/dkaraush/tinyasr/tree/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models) in one folder: `ar.tzf.gz`, `en-ru-uk.tzf.gz`, `tinylid.bin.gz`, `silero_vad.onnx.gz`, `tinypar.tpar.gz`.

```
cargo test --lib
cargo build --release --bin NoxDictation --example pack
target\release\examples\pack.exe target\release\NoxDictation.exe <folder of the models> out
```

`out` then holds the program and its setup file.

</details>

## Thanks and licence

The ear is [TinyASR](https://github.com/dkaraush/tinyasr) with its own models, the translation is [TinyTranslate](https://github.com/dkaraush/tinytranslate), and [Silero VAD](https://github.com/snakers4/silero-vad) hears where speech begins. The typeface is [Readex Pro](https://github.com/ThomasJockin/readexpro). See [NOTICES.txt](NOTICES.txt).

The code is under the [Apache License 2.0](LICENSE). The NOX name and logo are not part of that licence.
