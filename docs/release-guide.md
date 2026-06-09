# リリース手順 (GitHub Releases)

`v*` タグを push すると、GitHub Actions(`.github/workflows/release.yml`)が
**Windows と macOS(ユニバーサル)** の成果物を自動ビルドし、GitHub Releases に**下書き**を作成します。

## 1. クロスプラットフォーム対応について
- 本アプリは Tauri 2 + Rust + Next.js で、**Windows / macOS 両対応**(仕様 NFR-6)。
- **macOS 版は macOS 上でのみビルド可能**(Windows からのクロスビルド不可)。Mac 実機が無くても、本ワークフローが GitHub の macOS ランナーでビルドします。
- macOS はユニバーサルバイナリ(Intel + Apple Silicon)を 1 つの `.dmg` で配布します。

## 2. バージョンを更新する
リリース前に 3 ファイルのバージョンを揃えます(成果物のファイル名は `tauri.conf.json` の値が使われます)。

| ファイル | 場所 |
|---|---|
| `src-tauri/tauri.conf.json` | `"version"` |
| `src-tauri/Cargo.toml` | `[package] version` |
| `package.json` | `"version"` |

例: `0.1.0` → `0.1.1`。

## 3. タグを push してリリース
```sh
git add -A
git commit -m "release: v0.1.0"
git tag v0.1.0
git push origin main
git push origin v0.1.0      # ← このタグ push でワークフローが起動
```
> タグ名(`v0.1.0`)とアプリのバージョン(`0.1.0`)を一致させること。

## 4. 下書きを確認して公開
1. GitHub の **Actions** タブでビルド完了を待つ(Windows/macOS が並行ビルド)。
2. **Releases** に下書きが作成される。Windows(`.exe`/`.msi`)と macOS(`_universal.dmg`)のアセットが揃っているか確認。
3. リリースノート(下記の注意書きを含む)を確認し、**Publish release** で公開。

> 手動実行: Actions タブの「Release」ワークフローから `workflow_dispatch` でも起動できます。

---

## 5. リリースノートに必ず載せる注意書き

### macOS(必読)
署名・公証(notarization)をしていないため、初回起動時に Gatekeeper にブロックされます
(「"prediction-eval" は壊れているため開けません」等)。
**`/Applications` に入れた後、ターミナルで次を一度実行**してください(検疫属性の除去):

```sh
xattr -cr /Applications/*.app
```

アプリを特定する場合:
```sh
xattr -cr /Applications/prediction-eval.app
```

実行後は通常どおり起動できます。

### Windows
署名なしのため SmartScreen の警告が出ることがあります。「詳細情報」→「実行」で起動できます。

> これらの注意書きはワークフローの `releaseBody` にも記載済みで、生成される下書きに自動で入ります。

---

## 6. ローカルで手元ビルドする場合(任意)
各 OS 上で実行します(その OS 向けの成果物のみ生成)。
```sh
npm install
npm run tauri build
```
- Windows: `src-tauri/target/release/bundle/{nsis,msi}/...`
- macOS: `src-tauri/target/release/bundle/{dmg,macos}/...`
  - ユニバーサルにする場合: `npm run tauri build -- --target universal-apple-darwin`
    (事前に `rustup target add aarch64-apple-darwin x86_64-apple-darwin`)

---

## 7. 将来: 署名で xattr を不要にするには
- **macOS**: Apple Developer Program に加入し、Developer ID 署名 + notarization を行うと
  `xattr` 手順は不要になります。`tauri-action` は `APPLE_CERTIFICATE` 等のシークレットで対応可能。
- **Windows**: コードサイニング証明書で署名すると SmartScreen 警告を低減できます。
- いずれも有償。個人配布なら現状の「xattr 手順を案内する」方式で運用可能です。
