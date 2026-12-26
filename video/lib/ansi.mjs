// Turns the colour codes whyslow prints into HTML, one entry per line.
export function ansiLines(text) {
  const escape = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  let style = "";
  return text.replace(/\n$/, "").split("\n").map((line) => {
    let html = "";
    for (const [, code, chunk] of line.matchAll(/(?:\x1b\[([\d;]*)m)?([^\x1b]*)/g)) {
      if (code !== undefined) {
        const rgb = /\b39$/.test(code) ? [, 245, 235, 221] : code.match(/38;2;(\d+);(\d+);(\d+)/);
        style = rgb ? `color:rgb(${rgb[1]},${rgb[2]},${rgb[3]})${code.startsWith("1;") ? ";font-weight:700" : ""}` : "";
      }
      if (chunk) html += style ? `<span style="${style}">${escape(chunk)}</span>` : escape(chunk);
    }
    return html;
  });
}
