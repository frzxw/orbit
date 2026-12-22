// Run with Node and sharp 0.34 from the repository root. Rust builds use
// checked-in assets, so neither Node nor a vector renderer ships with Orbit.
const fs = require('node:fs');
const sharp = require('sharp');
const dir = 'assets/brand/';
const master = fs.readFileSync(dir + 'orbit.svg', 'utf8');
const light = master.replace('#171717', '#F4F3EF');
const glyph = light.match(/<path .*\/>/)[0];

function tile(scale) {
    const offset = 50 * (1 - scale);
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" role="img" aria-label="Orbit">
  <rect x="1" y="1" width="98" height="98" rx="23" fill="#171717" stroke="#494949" stroke-width="1"/>
  <g transform="translate(${offset} ${offset}) scale(${scale})">${glyph}</g>
</svg>
`;
}

function raster(svg, size) {
    const input = svg.replace('<svg ', `<svg width="${size * 4}" height="${size * 4}" `);
    return sharp(Buffer.from(input)).resize(size).png();
}

async function icons() {
    fs.writeFileSync(dir + 'orbit-light.svg', light);
    fs.writeFileSync(dir + 'app.svg', tile(0.72));
    await raster(light, 64).toFile(dir + 'orbit-light.png');
    // PNG entries preserve partial alpha, including the corners of the tile.
    const sizes = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
    const header = Buffer.alloc(6 + 16 * sizes.length);
    header.writeUInt16LE(1, 2);
    header.writeUInt16LE(sizes.length, 4);
    const parts = [header];
    let offset = header.length;
    for (const [i, size] of sizes.entries()) {
        const png = await raster(tile(size <= 24 ? 0.81 : 0.72), size).toBuffer();
        const base = 6 + i * 16;
        header[base] = header[base + 1] = size % 256;
        header.writeUInt16LE(1, base + 4);
        header.writeUInt16LE(32, base + 6);
        header.writeUInt32LE(png.length, base + 8);
        header.writeUInt32LE(offset, base + 12);
        parts.push(png);
        offset += png.length;
    }
    fs.writeFileSync(dir + 'orbit.ico', Buffer.concat(parts));
}
icons().catch(error => { console.error(error); process.exitCode = 1; });
