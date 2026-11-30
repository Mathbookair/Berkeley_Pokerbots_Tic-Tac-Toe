/** Inspect ZIP metadata without extracting, executing, or uploading a file. */
export const ZIP_MAX_BYTES = 25 * 1024 * 1024;
const EXPANDED_MAX_BYTES = 100 * 1024 * 1024;
const MAX_ENTRIES = 4096;
const FOOTER_BYTES = 22;
const MAX_COMMENT_BYTES = 65_535;
const CENTRAL_HEADER_BYTES = 46;
const MANIFEST_NAME = new TextEncoder().encode("bot.toml");

function footerOf(data) {
  // The standard ZIP footer sits immediately before an optional comment.
  for (let offset = data.byteLength - FOOTER_BYTES; offset >= 0; offset--) {
    if (data.getUint32(offset, true) === 0x06054b50 &&
        offset + FOOTER_BYTES + data.getUint16(offset + 20, true) === data.byteLength) {
      return offset;
    }
  }
  throw new Error("Could not read a ZIP index. Create a fresh ZIP with pokerbots package.");
}

export async function inspectBotZip(file) {
  if (file.size > ZIP_MAX_BYTES) {
    throw new Error("This ZIP is larger than the 25 MiB submission limit.");
  }

  const tailStart = Math.max(0, file.size - MAX_COMMENT_BYTES - FOOTER_BYTES);
  const tail = new DataView(await file.slice(tailStart).arrayBuffer());
  const footer = footerOf(tail);
  const disk = tail.getUint16(footer + 4, true);
  const directoryDisk = tail.getUint16(footer + 6, true);
  const diskCount = tail.getUint16(footer + 8, true);
  const count = tail.getUint16(footer + 10, true);
  const size = tail.getUint32(footer + 12, true);
  const start = tail.getUint32(footer + 16, true);
  const unsupported = "Use pokerbots check for this ZIP’s extended index.";

  if (disk !== 0 || directoryDisk !== 0 || count !== diskCount ||
      count === 0xffff || size === 0xffffffff || start === 0xffffffff) {
    throw new Error(unsupported);
  }
  if (count > MAX_ENTRIES) {
    throw new Error("This ZIP has more than the 4,096 allowed entries.");
  }
  if (start + size > tailStart + footer) {
    throw new Error("Could not read a complete ZIP index.");
  }

  const bytes = await file.slice(start, start + size).arrayBuffer();
  const directory = new DataView(bytes);
  let offset = 0;
  let expanded = 0;
  let hasManifest = false;
  for (let entry = 0; entry < count; entry++) {
    if (offset + CENTRAL_HEADER_BYTES > directory.byteLength ||
        directory.getUint32(offset, true) !== 0x02014b50) {
      throw new Error("Could not read a complete ZIP index.");
    }
    const entrySize = directory.getUint32(offset + 24, true);
    const nameLength = directory.getUint16(offset + 28, true);
    const extraLength = directory.getUint16(offset + 30, true);
    const commentLength = directory.getUint16(offset + 32, true);
    const nameStart = offset + CENTRAL_HEADER_BYTES;
    offset = nameStart + nameLength + extraLength + commentLength;
    if (offset > directory.byteLength) {
      throw new Error("Could not read a complete ZIP index.");
    }
    if (entrySize === 0xffffffff) {
      throw new Error(unsupported);
    }
    expanded += entrySize;
    if (expanded > EXPANDED_MAX_BYTES) {
      throw new Error("This ZIP declares more than the 100 MiB expanded limit.");
    }
    if (nameLength === MANIFEST_NAME.length) {
      const name = new Uint8Array(bytes, nameStart, nameLength);
      hasManifest ||= MANIFEST_NAME.every((byte, index) => name[index] === byte);
    }
  }
  if (!hasManifest) {
    throw new Error("Put bot.toml at the root of the ZIP, alongside your bot files.");
  }
  return { entries: count };
}
