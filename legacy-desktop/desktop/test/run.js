// Runs every test file in this process. Some restricted Windows sandboxes
// refuse Node's default test-runner child-process spawn; importing the files
// here keeps `npm test` usable there too while still using node:test.
await import('./lyrics.test.js');
await import('./providers.test.js');
await import('./server.test.js');
await import('./launcher.test.js');
