const systems = require('fs').readdirSync(`${__dirname}/../../assets/os`);

/** @type {import('@bacons/apple-targets/app.plugin').Config} */
module.exports = {
  type: 'watch',
  name: 'EagleWatch',
  displayName: 'Eagle',
  bundleIdentifier: '.watch',
  deploymentTarget: '10.0',
  icon: '../../assets/icon.png',
  colors: { $accent: '#0A84FF' },
  images: Object.fromEntries(systems.map((file) => [file.replace('.png', ''), `../../assets/os/${file}`])),
};
