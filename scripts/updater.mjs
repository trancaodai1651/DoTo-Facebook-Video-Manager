import { mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [command, platform] = process.argv.slice(2);
const { version } = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
if (command === "config" && (platform === "windows" || platform === "macos")) {
  const pubkey = process.env.DOTO_UPDATE_PUBKEY?.trim();
  if (!pubkey) throw new Error("DOTO_UPDATE_PUBKEY is required for signed updates.");
  if (!process.env.TAURI_SIGNING_PRIVATE_KEY && !(platform === "windows" && process.env.TAURI_SIGNING_PRIVATE_KEY_PATH)) {
    throw new Error("Configure the private key in the build environment to produce signed update packages.");
  }
  mkdirSync(".work", { recursive: true });
  writeFileSync(".work/updater.json", JSON.stringify({
    bundle: { createUpdaterArtifacts: platform === "macos" },
    plugins: { updater: { pubkey, requireSignedVersion: true } },
  }));
} else if (command === "manifest") {
  const directory = platform || "release";
  const release = `https://github.com/trancaodai1651/DoTo-Facebook-Video-Manager/releases/download/v${version}`;
  const files = {
    "windows-x86_64-nsis": "DoTo-Facebook-Video-Manager-Setup.exe",
    "windows-x86_64-msi": "DoTo-Facebook-Video-Manager.msi",
    "darwin-universal": "DoTo-Facebook-Video-Manager.app.tar.gz",
  };
  const platforms = Object.fromEntries(Object.entries(files).map(([target, file]) => {
    const signature = readFileSync(join(directory, `${file}.sig`), "utf8").trim();
    if (!signature || !statSync(join(directory, file)).size) {
      throw new Error(`Missing signed package for ${target}`);
    }
    return [target, { signature, url: `${release}/${file}` }];
  }));
  writeFileSync(join(directory, "latest.json"), JSON.stringify({ version, platforms }, null, 2) + "\n");
} else {
  throw new Error("Use updater.mjs config windows|macos or updater.mjs manifest [artifact-directory].");
}
