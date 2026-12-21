// Offline converter for the single-mesh, uncompressed Quaternius Standard exports.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { generateTangents } = require('mikktspace');
const { validateBytes } = require('gltf-validator');

const assets = path.resolve(__dirname, '../../assets');
const source = path.join(assets, 'source/quaternius/downtown-city-megakit-standard');
const input = path.join(source, 'Exports/glTF (Godot)');
const output = path.join(assets, 'runtime/downtown-city');
const check = process.argv.includes('--check');
const files = new Map();

function folder(name) {
  const prefix = name.split('_')[0];
  switch (prefix) {
    case 'Building': return 'buildings';
    case 'Street': return 'roads';
    case 'Sidewalk': return 'sidewalks';
    case 'Decal': return 'decals';
    case 'Prop': return 'props';
    default: return 'modules/' + prefix.toLowerCase();
  }
}

function localFile(uri) {
  assert.match(uri, /^[\w.-]+\.(bin|png)$/);
  return fs.readFileSync(path.join(input, uri));
}

function pad(data, fill = 0) {
  return Buffer.concat([data, Buffer.alloc((4 - data.length % 4) % 4, fill)]);
}

function chunk(kind, data) {
  const header = Buffer.alloc(8);
  header.writeUInt32LE(data.length);
  header.write(kind, 4, 'ascii');
  return Buffer.concat([header, data]);
}

// Preserve triangle order. Split a vertex only where adjacent faces need
// different tangent frames, including mirrored UV islands.
function splitSeams(indices, attributes) {
  function corners(key, width) {
    const values = attributes[key];
    const out = new Float32Array(indices.length * width);
    indices.forEach((v, i) => out.set(values.subarray(v * width, (v + 1) * width), i * width));
    return out;
  }
  const tangents = generateTangents(
    corners('POSITION', 3), corners('NORMAL', 3), corners('TEXCOORD_0', 2)
  );
  const seen = new Map(), vertices = [], frames = [];
  const remapped = indices.map((v, i) => {
    const frame = tangents.subarray(4 * i, 4 * i + 4);
    frame[3] *= -1; // glTF texture coordinates
    const key = v + '/' + frame.join(',');
    if (!seen.has(key)) {
      assert(vertices.length < 65535, 'Index exceeds the 16-bit export format');
      seen.set(key, vertices.length);
      vertices.push(v);
      frames.push(...frame);
    }
    return seen.get(key);
  });
  return { indices: remapped, vertices, tangents: new Float32Array(frames) };
}

const types = {5121: Uint8Array, 5123: Uint16Array, 5126: Float32Array};
const widths = {SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4};

function convert(doc, destination) {
  assert.equal(doc.asset.version, '2.0');
  assert.equal(doc.buffers.length, 1);
  assert.equal(doc.meshes.length, 1);
  assert(!doc.animations && !doc.skins && !doc.extensionsUsed);
  const bin = new Uint8Array(localFile(doc.buffers[0].uri));
  assert.equal(bin.length, doc.buffers[0].byteLength);
  for (const image of doc.images || []) {
    const texture = 'textures/' + image.uri.toLowerCase();
    if (!files.has(texture)) files.set(texture, localFile(image.uri));
    image.uri = path.posix.relative(path.posix.dirname(destination), texture);
  }

  const { accessors, bufferViews } = doc;
  const parts = [];
  let offset = 0, triangles = 0;
  doc.accessors = [];
  doc.bufferViews = [];

  function read(id) {
    const a = accessors[id], v = bufferViews[a.bufferView];
    assert(!v.byteStride && !a.sparse && v.buffer === 0);
    return new types[a.componentType](bin.buffer, (v.byteOffset || 0) + (a.byteOffset || 0),
      a.count * widths[a.type]);
  }

  function append(meta, values) {
    const target = meta.type === 'SCALAR' ? 34963 : 34962;
    const bytes = Buffer.from(values.buffer, values.byteOffset, values.byteLength);
    const view = {buffer: 0, byteOffset: offset, byteLength: bytes.length, target};
    const bufferView = doc.bufferViews.push(view) - 1;
    const block = pad(bytes);
    parts.push(block);
    offset += block.length;
    return doc.accessors.push({...meta, bufferView, byteOffset: 0,
      count: values.length / widths[meta.type]}) - 1;
  }

  for (const p of doc.meshes[0].primitives) {
    assert(!p.targets && (p.mode ?? 4) === 4);
    const indices = read(p.indices);
    assert(indices instanceof Uint16Array && indices.length % 3 === 0);
    triangles += indices.length / 3;
    const normal = doc.materials[p.material].normalTexture;
    assert(!normal?.texCoord);
    const attrs = Object.entries(p.attributes);
    const data = Object.fromEntries(attrs.map(([k, id]) => [k, read(id)]));
    const seam = normal && !data.TANGENT ? splitSeams(indices, data) : null;
    for (const [key, id] of attrs) {
      const meta = accessors[id], values = data[key], width = widths[meta.type];
      let out = values;
      if (seam) {
        out = new values.constructor(seam.vertices.length * width);
        seam.vertices.forEach((v, i) => {
          out.set(values.subarray(v * width, (v + 1) * width), i * width);
        });
      }
      p.attributes[key] = append(meta, out);
    }
    if (seam) {
      p.attributes.TANGENT = append({componentType: 5126, type: 'VEC4'}, seam.tangents);
    }
    p.indices = append(accessors[p.indices], seam?.indices ?? indices);
  }

  doc.buffers = [{byteLength: offset}];
  const json = chunk('JSON', pad(Buffer.from(JSON.stringify(doc)), 32));
  const mesh = chunk('BIN\0', Buffer.concat(parts));
  const header = Buffer.alloc(12);
  header.write('glTF');
  header.writeUInt32LE(2, 4);
  header.writeUInt32LE(12 + json.length + mesh.length, 8);
  files.set(destination, Buffer.concat([header, json, mesh]));
  return triangles;
}

async function main() {
  const models = [];
  for (const name of fs.readdirSync(input).filter(s => s.endsWith('.gltf')).sort()) {
    const id = name.slice(0, -5).toLowerCase();
    const file = folder(name) + '/' + id + '.glb';
    assert(!files.has(file), 'Duplicate visual asset ' + file);
    const doc = JSON.parse(fs.readFileSync(path.join(input, name)));
    const triangles = convert(doc, file);
    models.push({id, file, source: name, triangles});
  }
  assert(models.length, 'No Downtown models found');
  const textures = [...files.keys()].filter(p => p.endsWith('.png')).sort();
  const manifest = {pack: 'downtown-city', author: 'Quaternius', license: 'CC0-1.0',
    models, textures};
  files.set('manifest.json', Buffer.from(JSON.stringify(manifest, null, 2) + '\n'));
  files.set('LICENSE.txt', fs.readFileSync(path.join(source, 'License_Standard.txt')));

  // Validate the whole pack before publishing. Resolve only known runtime files.
  for (const {file} of models) {
    const result = await validateBytes(new Uint8Array(files.get(file)), {
      uri: file, maxIssues: 0,
      externalResourceFunction: async uri => {
        const key = path.posix.join(path.posix.dirname(file), uri);
        assert(textures.includes(key), 'Unresolved texture ' + uri);
        return new Uint8Array(files.get(key));
      }
    });
    const problems = result.issues.messages.filter(m => m.severity <= 1);
    assert.equal(problems.length, 0, file + ' ' + JSON.stringify(problems.slice(0, 3)));
  }

  for (const [key, data] of files) {
    const file = path.join(output, key);
    if (fs.existsSync(file) && fs.readFileSync(file).equals(data)) continue;
    assert(!check, 'Missing or changed asset ' + key);
    fs.mkdirSync(path.dirname(file), {recursive: true});
    fs.writeFileSync(file, data);
  }
  for (const key of fs.readdirSync(output, {recursive: true})) {
    if (/\.(glb|png)$/i.test(key)) {
      assert(files.has(key.split(path.sep).join('/')), 'Unexpected asset ' + key);
    }
  }
  console.log(check ? 'Verified' : 'Built', models.length, 'GLBs and', textures.length,
    'shared textures. Khronos validation passed with no errors or warnings.');
}

main().catch(error => { console.error(error); process.exitCode = 1; });
