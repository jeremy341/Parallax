# Parallax Active Editor

An opt-in VS Code extension for Parallax's temporary Markdown-reading pilot. Use a tracker build that includes the editor pane endpoint. In VS Code, enable **Parallax Active Editor: Enabled** after installing the extension.

A user-caused keyboard or mouse selection change in the active local Markdown text editor can support a capped quiet gap. Merely opening a tab, keeping a split visible, or using a rendered Markdown preview does not report reading evidence. Reports go to Parallax on loopback. The extension sends the Markdown file path or a clear event, never text, selections, keys, or mouse coordinates. The tracker applies exclusions and stores at most the project-relative Markdown path.

This is not a Marketplace release. From this directory, run `npm test` and `npx @vscode/vsce package`, then use VS Code's **Extensions: Install from VSIX** command. The extension does not report remote files.
