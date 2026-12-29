// Layouts in play pixels. Put the activity near the middle, clear of the tool palettes. `calm` is the scene a page
// opens on: nothing hangs in the air, and the water starts a little uneven so it goes on moving.
export const scenes = [
  {
    id: '@mill', name: 'Sand mill', requires: ['machinery'], sky: 'dunes', material: 'sand',
    description: 'Feed more sand into the mill.',
    build({w,h,box,disc,hammer}) {
      const pair = w >= 245;
      const y = Math.max(59, Math.round(h*.38));
      for (const x of pair ? [w/2-60,w/2+60] : [w/2]) {
        hammer(x,y,x<w/2 ? -1 : 1);
        disc('sand',x,Math.min(h-20,y+63),17);
      }
      box('sand',0,0,w,Math.min(17,y-44));
    },
  },
  {
    id: '@rotors', name: 'Water wheels', requires: ['machinery'], sky: 'cavern', material: 'water',
    description: 'Pour water over the paddles.',
    build({w,h,box,rotor,calm}) {
      const r = Math.floor(Math.min(46,w*.19,h*.23));
      const y = Math.round(h*.39);
      for (const side of [-1,1]) rotor(w/2+side*(r+5),y,r,side*.85);
      box('water',0,0,w,y-r+8);
      if(calm)box('water',0,y-r+8,w*.4,y-r+15);
      else box('water',w*.36,h*.69,w*.64,h*.84);
    },
  },
  {
    id: '@pegs', name: 'Particle sorter', sky: 'observatory', material: 'sand',
    description: 'Pour more sand over the pegs.',
    build({w,h,disc}) {
      const n=w<210?3:5, pitch=w/n;
      const radius=Math.floor(Math.min(pitch*.36,h*.11));
      for(let row=0;row<3;row++){
        for(let i=0;i<n-row%2;i++)disc('rock',(i+.5+row%2*.5)*pitch,h*(.17+.16*row),Math.ceil(radius*.32));
      }
      const mix=n===3?['water','sand','snow']:['water','sand','orange juice','snow','purple sea'];
      mix.forEach((m,i)=>disc(m,(i+.5)*pitch,h*.73,radius));
    },
  },
  {
    id: '@lagoon', name: 'Blob lagoon', sky: 'aurora', material: 'water',
    description: 'Raise the blobs with more water.',
    build({w,h,box,blob}) {
      box('water',0,0,w,h*.26);
      for(const x of [0,.82])box('water',x*w,h*.26,(x+.18)*w,h*.58);
      const n=w<200?3:5;
      for(let i=0;i<n;i++)blob(w*(.24+.52*i/(n-1)),h*(.58+.08*(i%2)));
    },
  },
  {
    id: '@chamber', name: 'Lava cube', requires: ['gelatin'], sky: 'city', material: 'water',
    description: 'Bury the cube in gravel.',
    build({w,h,box,cube}) {
      box('water',0,0,w,h*.17);
      const size=Math.min(w,h)>=185?2:0;
      cube(w/2,h*.62,'lava',size);
      if(w>=260)for(const x of [.18,.82])cube(x*w,h*.52,x<.5?'honey':'water',0);
    },
  },
  {
    id: '@spillway', name: 'Twin falls', sky: 'forest', material: 'water',
    description: 'Fill the pool to the brim.',
    build({w,h,box}) {
      for(const left of [0,.76]){
        box('rock',w*left,0,w*(left+.24),h*.54);
        box('water',w*left,h*.54,w*(left+.24),h*.9);
      }
      box('rock',w*.39,0,w*.61,h*.26);
      box('sand',w*.39,h*.26,w*.61,h*.4);
    },
  },
];

export function buildScene(scene, view, ids, width, height, wall, calm = false) {
  const d=wall/4, w=width/d, h=height/d;
  const px=value=>wall+Math.round(value)*d;
  const box=(m,l,b,r,t)=>view.paint(ids[m],px(l),px(b),px(r),px(t));
  const place=id=>{if(id==null)throw Error('No space in '+scene.name);};
  scene.build({
    w,h,box,calm,
    disc(m,x,y,r){
      for(let j=-r;j<=r;j++){
        const a=Math.floor(Math.sqrt(r*r-j*j));
        box(m,x-a,y+j,x+a+1,y+j+1);
      }
    },
    hammer(x,y,speed){place(view.workshop_place(4,px(x),px(y),speed,2));},
    rotor(x,y,r,speed){
      place(view.platform(px(x-r),px(y-2),2*r*d,5*d,ids.wood,false));
      place(view.workshop_place(3,px(x),px(y),speed,2));
    },
    blob(x,y){place(view.spawn_blob_shape(px(x),px(y),2,1,0));},
    cube(x,y,fill,size){place(view.spawn_gelatin_sized(px(x),px(y),ids[fill],size));},
  });
}
