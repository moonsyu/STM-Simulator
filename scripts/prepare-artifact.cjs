// Prepare a download from this build only; old EXEs are never included.
const fs = require('node:fs/promises');
const path = require('node:path');
const {createHash} = require('node:crypto');
const assert = require('node:assert/strict');
const {execFileSync} = require('node:child_process');
const {cleanArtifactOutput} = require('./clean-build.cjs');

(async () => {
  const root = path.resolve(__dirname, '..');
  const pkg = JSON.parse(await fs.readFile(path.join(root, 'package.json'), 'utf8'));
  const name = 'STM-Simulator.exe';
  const {releaseFolder} = await import('./cargo.mjs');
  const {licensesText} = await import('./rust-licenses.mjs');
  const output = path.join(root, 'outputs', 'artifact');
  const web = path.join(root, 'work', 'web');
  // The files the program was built with (scripts/build-web.mjs): this source's, and no reference media or fixtures.
  // tests/release/packaged.test.mjs compares them with the ones inside the program.
  const entries = [];
  async function list(directory) {
    for (const item of await fs.readdir(path.join(web, directory), {withFileTypes: true})) {
      const file = directory ? directory + '/' + item.name : item.name;
      if (item.isDirectory()) await list(file); else entries.push(file);
    }
  }
  await list('');
  assert.ok(!entries.some(p => /^(assets|work|outputs|test-results|tests|scripts)(\/|$)/.test(p)), 'Reference media and test fixtures must not be packaged');
  for (const file of ['src/feature-examples.js', 'src/component-examples.js']) assert.ok(!entries.includes(file), 'Removed example module must not be packaged: ' + file);
  for (const file of ['index.html', 'src/editor-search.js', 'src/hal-examples.js', 'src/rust/stm-core.wasm.js', 'src/hal-stdio.js', 'src/device-defs.js', 'src/device-buses.js', 'src/device-motion.js', 'src/device-ui.js', 'src/native-ide-ui.js', 'src/update-ui.js', 'src/ide-ui.js', 'src/shell.js', 'src/generated/code-editor.js', 'src/generated/editor.worker.js', 'LICENSE', 'THIRD_PARTY_NOTICES.md']) assert.ok(entries.includes(file), 'Missing file: ' + file);
  for (const file of entries) assert.deepEqual(await fs.readFile(path.join(web, file)), await fs.readFile(path.join(root, file)), 'Packaged file differs from source: ' + file);
  for (const item of await fs.readdir(path.join(root, 'src'), {recursive: true, withFileTypes: true})) {
    if (item.isFile()) assert.ok(entries.includes(path.relative(root, path.join(item.parentPath, item.name)).replaceAll('\\', '/')), 'Missing source module: ' + item.name);
  }
  for (const [source, target] of [['LICENSE', 'MONACO-LICENSE.txt'], ['ThirdPartyNotices.txt', 'MONACO-NOTICES.txt']]) {
    assert.deepEqual(await fs.readFile(path.join(web, 'src/generated', target)), await fs.readFile(path.join(root, 'node_modules/monaco-editor', source)), 'Changed editor notice: ' + target);
  }
  assert.doesNotMatch(await fs.readFile(path.join(web, 'src/hal-examples.js'), 'utf8'), /\bSerial\d*\./, 'Shipped examples must use HAL and stdio');
  assert.ok(!entries.some(p => /\.png$/i.test(p) && p !== 'desktop/icons/stm-simulator.png'), 'Only the app icon PNG may be packaged');
  assert.match(await fs.readFile(path.join(web, 'index.html'), 'utf8'), /<title>STM Simulator<\/title>/, 'Packaged app must display the current product name');

  const binary = await fs.readFile(path.join(releaseFolder('app'), 'stm-simulator.exe'));
  assert.equal(binary.subarray(0, 2).toString(), 'MZ', 'Expected Windows executable');
  // Check the actual default Windows icon and version, not just the configuration.
  const resedit = require('resedit');
  const icon = resedit.Data.IconFile.from(await fs.readFile(path.join(root, 'desktop/icons/stm-simulator.ico')));
  const resources = resedit.NtExecutableResource.from(resedit.NtExecutable.from(binary));
  const groups = resedit.Resource.IconGroupEntry.fromEntries(resources.entries).sort((a, b) => Number(a.id) - Number(b.id));
  assert.ok(groups.length, 'Missing Windows icon');
  const items = groups[0].getIconItemsFromEntries(resources.entries);
  for (const size of [16, 32, 48, 256]) {
    const expected = icon.icons.find(item => item.data.width === size).data;
    const actual = items.find(item => (item.width || 256) === size);
    assert.ok(actual?.isRaw(), `Missing ${size}px app icon`);
    assert.deepEqual(Buffer.from(actual.bin), Buffer.from(expected.bin), `Wrong ${size}px app icon`);
  }
  const [version] = resedit.Resource.VersionInfo.fromEntries(resources.entries);
  const strings = version.getStringValues(version.getAllLanguagesForStringValues()[0]);
  assert.equal(strings.ProductVersion, pkg.version, 'Packaged version must match source');
  assert.equal(strings.ProductName, 'STM Simulator', 'Packaged name must be the product name');

  const hash = createHash('sha256').update(binary).digest('hex');
  // Replace a recognized older bundle only after the new binary and notices pass.
  // Unknown files and running executables abort without deleting the previous bundle.
  await cleanArtifactOutput(root, {outputDirectory: 'outputs'});
  await fs.mkdir(output, {recursive: true});
  await fs.writeFile(path.join(output, name), binary);
  await fs.writeFile(path.join(output, 'RUST-LICENSES.txt'), licensesText());
  for (const file of ['README.md', 'LICENSE', 'THIRD_PARTY_NOTICES.md']) await fs.copyFile(path.join(root, file), path.join(output, file));
  for (const file of ['MONACO-LICENSE.txt', 'MONACO-NOTICES.txt', 'DOMPURIFY-LICENSE.txt']) await fs.copyFile(path.join(root, 'src/generated', file), path.join(output, file));
  await fs.mkdir(path.join(output, 'docs'));
  for (const file of ['DIAGNOSTICS.md', 'COPYRIGHT-REVIEW.md', 'APP-ICON.md', 'SKETCH-API.md', 'HAL-API.md', 'IDE.md', 'MCU-DEFAULTS.md', 'UPDATES.md', 'DEVICE-DOCS.md', 'DEVICE-CATALOG.md', 'device-model-gallery.html', 'DEVICE-VISUAL-REFERENCES.md', 'device-reference-gallery.html', 'device-visual-references.json']) {
    await fs.copyFile(path.join(root, 'docs', file), path.join(output, 'docs', file));
  }
  await fs.writeFile(path.join(output, 'SHA256.txt'), `${hash}  ${name}\n`);
  await fs.writeFile(path.join(output, 'update-manifest.json'), JSON.stringify({schemaVersion:1, version:pkg.version, filename:name, bytes:binary.length, sha256:hash}, null, 2) + '\n');
  const commit=process.env.GITHUB_SHA||execFileSync('git',['rev-parse','HEAD'],{cwd:root,encoding:'utf8',windowsHide:true}).trim();
  const sourceDirty=!!execFileSync('git',['status','--porcelain','--untracked-files=no'],{cwd:root,encoding:'utf8',windowsHide:true}).trim();
  assert.match(commit,/^[a-f0-9]{40}$/,'Build commit must be recorded');
  if(process.env.GITHUB_ACTIONS){assert.ok(process.env.GITHUB_RUN_ID&&process.env.GITHUB_REPOSITORY,'CI provenance is required');assert.equal(sourceDirty,false,'Release build source must be committed');}
  await fs.writeFile(path.join(output, 'BUILD-INFO.json'), JSON.stringify({
    version: pkg.version, filename: name, bytes: binary.length, sha256: hash,
    commit,sourceDirty,
    workflow: process.env.GITHUB_RUN_ID ? `https://github.com/${process.env.GITHUB_REPOSITORY}/actions/runs/${process.env.GITHUB_RUN_ID}` : 'local',
    builtAt: new Date().toISOString()
  }, null, 2) + '\n');
  console.log(`Verified ${name}: ${binary.length} bytes, SHA-256 ${hash}`);
})().catch(error => { console.error(error); process.exitCode = 1; });
