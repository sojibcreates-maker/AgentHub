import { cpSync, readFileSync, rmSync, writeFileSync } from "node:fs";

const source = new URL("../src-tauri/icons/android/", import.meta.url);
const destination = new URL("../src-tauri/gen/android/app/src/main/res/", import.meta.url);
const configPath = new URL("../src-tauri/tauri.conf.json", import.meta.url);
const { productName } = JSON.parse(readFileSync(configPath, "utf8"));
const enAppLabel = (productName || "AgentHub").replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

cpSync(source, destination, { recursive: true });

const stringsPath = new URL("values/strings.xml", destination);
const strings = readFileSync(stringsPath, "utf8");
const replaceLabels = (xml, label) =>
  xml.replace(
    /(<string name="(?:app_name|main_activity_title)">)[^<]*(<\/string>)/g,
    (_match, openingTag, closingTag) => `${openingTag}${label}${closingTag}`,
  );

const defaultStrings = replaceLabels(strings, enAppLabel);
if (defaultStrings !== strings) {
  writeFileSync(stringsPath, defaultStrings);
}

rmSync(new URL("values-zh/", destination), { recursive: true, force: true });
rmSync(new URL("drawable/ic_launcher_background.xml", destination), { force: true });
rmSync(new URL("drawable-v24/ic_launcher_foreground.xml", destination), { force: true });

const manifestPath = new URL("../src-tauri/gen/android/app/src/main/AndroidManifest.xml", import.meta.url);
try {
  const manifest = readFileSync(manifestPath, "utf8");
  if (!manifest.includes("android:roundIcon=")) {
    const patched = manifest.replace(
      'android:icon="@mipmap/ic_launcher"',
      'android:icon="@mipmap/ic_launcher"\n        android:roundIcon="@mipmap/ic_launcher_round"',
    );
    if (patched !== manifest) writeFileSync(manifestPath, patched);
  }
} catch {}
