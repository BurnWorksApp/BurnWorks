# BurnWorks language packs

A language pack shows BurnWorks in another language. Packs are standard gettext `.po` files, the format most translation programs use.

## Use a pack

1. Download a `.po` file from this folder.
2. In BurnWorks, choose **Language > Language Packs > Load a Language Pack...** and pick the file.
3. BurnWorks switches to that language right away and remembers it.

Any word a pack does not translate stays in English. You can remove a pack at any time with **Language > Language Packs > Remove a Language Pack**.

## Make or fix a pack

1. In BurnWorks, choose the language to start from: English for a new language, or a built-in language to correct it.
2. Choose **Language > Language Packs > Export for Translating...** and save the `.po` file.
3. Open the file in a translation program such as [Poedit](https://poedit.net/) (free). Set the language under Translation > Properties, then type a translation under each English text.
   - Keep every `{}` part: these parts show numbers and names. `{1}`, `{2}`... may put them in another order.
   - Keep the line breaks.
4. Load your file with **Load a Language Pack...** to see it in BurnWorks.

## Share a pack

Open a [new issue](https://github.com/BurnWorksApp/BurnWorks/issues/new?labels=enhancement&title=Language%20pack%3A%20), attach your `.po` file (zip it if GitHub refuses the file type), and say which language it is. Shared packs are added to this folder so everyone can use them.

Built-in languages: English, Čeština, Español, Русский, and a just-for-fun Canadian, eh?
