import assert from "node:assert/strict";
import { access, readFile } from "node:fs/promises";
import { test } from "node:test";
import { inspectBotZip, ZIP_MAX_BYTES } from "../zip-check.mjs";

const site = new URL("../../target/pages/", import.meta.url);
const download = (name) => readFile(new URL(`downloads/${name}-starter.zip`, site));

test("page assets and downloads resolve at the repository URL", async () => {
  const html = await readFile(new URL("index.html", site), "utf8");
  for (const match of html.matchAll(/(?:src|href)="(\.\/[^"]+)"/g)) {
    await access(new URL(match[1], site));
  }
  await access(new URL(".nojekyll", site));
});

test("both source downloads have a root manifest", async () => {
  assert.deepEqual(await inspectBotZip(new Blob([await download("python")])), { entries: 3 });
  assert.deepEqual(await inspectBotZip(new Blob([await download("cpp")])), { entries: 4 });
});

test("checks the compressed and declared expanded limits", async () => {
  await assert.rejects(inspectBotZip({ size: ZIP_MAX_BYTES + 1 }), /25 MiB/);

  const data = await download("python");
  const footer = data.length - 22;
  const directoryOffset = data.readUInt32LE(footer + 16);
  data.writeUInt32LE(100 * 1024 * 1024 + 1, directoryOffset + 24);
  await assert.rejects(inspectBotZip(new Blob([data])), /100 MiB/);
});

test("rejects a missing root manifest and an unreadable archive", async () => {
  const data = await download("python");
  const manifest = Buffer.from("bot.toml");
  Buffer.from("x/b.toml").copy(data, data.lastIndexOf(manifest));
  await assert.rejects(inspectBotZip(new Blob([data])), /root of the ZIP/);
  await assert.rejects(inspectBotZip(new Blob(["not a ZIP"])), /ZIP index/);
});
