// Workshop presentation. World distances are in the original sprite's pixels.
export const feedback = {
  ahead: 80, hand: 17,          // face forward at hand height until the first scene input
  idleGap: 4, activeGap: 2,     // tighten around the aim point without covering it
  stroke: 3,                    // short pixel arms stay distinct from the stream
  contactTicks: 10,             // hold the location longer than the four-tick enemy flash
  contactGap: 6,                // place the four corners outside the centre of a walker
  contactRise: 9,               // enemy state reports the soles
  active: '#ffcb48',            // amber stays warm against cyan spray
  hit: '#ff9054',               // warm contact remains distinct from held input
  idle: '#f0f6ff',
  outline: '#10141d',
};

export const response = {
  stopMs: 3*1000/60,      // three display beats on contact, never a backlog of world time
  repeatMs: 140,          // group sustained fluid damage into single accents
  offsetPx: 3,            // CSS pixels, independent of room size
  blinkTicks: 5,          // pulse the player's outline during the grace interval
  landingHz: 105,         // low footfall below contact and defeat notes
  landingTicks: 10,       // a brief puff before the next stride
  landingSpeed: 1.4,      // m/s, ignore small footing adjustments
  landingWidth: 11,       // authored pixels beyond the boot
  burstTicks: 16,         // keep the defeat readable as the sprite vanishes
  burstCount: 12,         // sparse sparks keep the scene visible
  burstRadius: 18,        // a little under a robot width
  actionHz: 610,              // higher start note separates action from impact
  soundHz: 360,           // a short midrange note, lower on defeat
  defeatHz: 185,
  soundSeconds: .085,     // decay well before the next distinct hit
  volume: .045,
};

export const camera = {
  zoom: 1.5,                   // retain two thirds of each room dimension
  bodyCentre: 18,              // anchor halfway up the standing sprite
  quietX: 7, quietY: 16,       // ignore toe adjustments and small drops
  leadPx: 15,                  // just beyond one half of the sprite width
  settle: 0.22,                // remove most of the gap in ten simulation ticks
  stopGap: 0.08,               // end the ease before subpixel drift becomes visible
};
