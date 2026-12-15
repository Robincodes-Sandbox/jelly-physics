// Release switches are opt-out per page. Unknown names have no effect.
export const features = Object.freeze({
  player: 'Place and control the Workshop player.',
  enemies: 'Place walkers and drones and include the Workshop patrol.',
  machinery: 'Place platforms, pins, motors, hammers and catapults.',
  gelatin: 'Place liquid-filled gelatin cubes.',
  pressure: 'Adjust how firmly a newly placed blob rebounds.',
  lighting: 'Show material lighting and its toolbar switch.',
  presets: 'Offer built-in scenes alongside saved setups.',
  intro: 'Show the first-visit guide and its reopen control.',
});
const overrides = new Set((new URLSearchParams(location.search).get('flags') || '').split(',').map(s => s.trim()));
export const enabled = name => Object.hasOwn(features, name) && !overrides.has('-' + name);

const placements = {
  player: ['player'], enemies: ['walker', 'drone'], gelatin: ['gelatin'],
  machinery: ['platform', 'pin', 'pivot', 'release', 'motor', 'hammer', 'catapult'],
};
export function filterPlacements(select) {
  for (const [name, kinds] of Object.entries(placements)) {
    if (!enabled(name)) for (const kind of kinds) select.querySelector(`option[value="${kind}"]`)?.remove();
  }
  for (const group of select.querySelectorAll('optgroup')) if (!group.children.length) group.remove();
}
