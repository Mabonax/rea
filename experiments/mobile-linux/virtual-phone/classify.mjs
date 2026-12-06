export function classifyGraphics(output, exitCode) {
  if (exitCode !== 0 || typeof output !== "string" ||
      /REA_GRAPHICS_FAILED|Kernel panic - not syncing:/u.test(output)) return false;
  const lines = output.split(/\r?\n/u).slice(0,-1).map(line => line.trimEnd());
  const markers = ["REA_GRAPHICS_DRM_OK", "REA_GRAPHICS_WAYLAND_OK",
    "REA_GRAPHICS_INPUT_ADVERTISED", "REA_GRAPHICS_STOPPED"];
  let last = -1;
  for (const marker of markers) {
    const index = lines.indexOf(marker);
    if (index <= last || index !== lines.lastIndexOf(marker)) return false;
    last = index;
  }
  return lines.findIndex(line => /reboot: Power down$/u.test(line)) > last;
}

export function classifyIntegrated(output, exitCode) {
  if (!classifyGraphics(output, exitCode)) return false;
  const lines = output.split(/\r?\n/u).slice(0,-1).map(line=>line.trimEnd());
  const ready = lines.indexOf("REA_GRAPHICS_INPUT_READY");
  const delivered = lines.indexOf("REA_GRAPHICS_INPUT_DELIVERED");
  return ready > lines.indexOf("REA_GRAPHICS_INPUT_ADVERTISED") &&
    delivered > ready && delivered < lines.indexOf("REA_GRAPHICS_STOPPED") &&
    ready === lines.lastIndexOf("REA_GRAPHICS_INPUT_READY") &&
    delivered === lines.lastIndexOf("REA_GRAPHICS_INPUT_DELIVERED");
}
