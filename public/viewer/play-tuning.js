// Workshop presentation. World distances are in the original sprite's pixels.
export const feedback = {
  ahead: 80, hand: 17,          // face forward at hand height until the first scene input
  idleGap: 4, activeGap: 2,     // tighten around the aim point without covering it
  stroke: 3,                    // short pixel arms stay distinct from the stream
  contactTicks: 10,             // hold the location longer than the four-tick enemy flash
  contactGap: 6,                // place the four corners outside the centre of a walker
  contactRise: 9,               // enemy state reports the soles
  active: '#60f6e6',            // mint contrasts with water
  hit: '#ff9054',               // warm contact remains distinct from held input
  idle: '#f0f6ff',
  outline: '#10141d',
};
