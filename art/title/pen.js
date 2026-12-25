// The pen: palette, shapes and halftone that every drawing shares. Drawings are strings of SVG in 720p pixels.
const C={ink:'#120D1F',paper:'#FFF7E6',yel:'#FFCB2E',yelD:'#E09A1F',pink:'#F2478C',pinkD:'#B92263',red:'#EE3B34',redD:'#A3142F',redL:'#FF9C8C',
 blue:'#35A9DB',blueD:'#1D7CB0',org:'#FA7339',orgM:'#CB5B36',pur:'#7B47C4',purD:'#4F2F95',purL:'#CFAEF5',grn:'#7CC24A',grnD:'#4C9130',
 skin:'#FF8238',skinD:'#E4572B',skinL:'#FFA869',cloth:'#4A4570',clothD:'#2F2A52',shade:'#C9BCD8'};
const D='Knewave';
const P=p=>p.map(a=>a.map(n=>+n.toFixed(1)).join(',')).join(' ');
const poly=(p,f,x='')=>`<polygon points="${P(p)}" fill="${f}" ${x}/>`;
const path=(d,f='none',x='')=>`<path d="${d}" fill="${f}" ${x}/>`;
const oval=(x,y,rx,ry,f,o='')=>`<ellipse cx="${x}" cy="${y}" rx="${rx}" ry="${ry}" fill="${f}" ${o}/>`;
const g=(t,s)=>`<g transform="${t}">${s}</g>`;
const K=(w,c=C.ink)=>`stroke="${c}" stroke-width="${w}" stroke-linejoin="round" stroke-linecap="round"`;
const line=(d,w,c)=>path(d,'none',K(w,c));
let id=0;
const clip=(shape,s)=>`<clipPath id="c${++id}">${shape}</clipPath><g clip-path="url(#c${id})">${s}</g>`;
const inside=(d,s)=>clip(path(d),s);
// flat fill, shadow shape, halftone where the two meet, and an ink line
const form=(d,base,shadow='',over='',w=6)=>path(d,base)+inside(d,shadow+over)+line(d,w);
// rubber-hose limb: ink, dark side, light side
const limb=(d,w,c,dark)=>line(d,w+11)+line(d,w,dark)+g('translate(-3 -3)',line(d,w*.68,c));
// halftone on a 45 degree grid, radius from r(x,y), both 0 to 1 across the box
function dots(x0,y0,x1,y1,step,r,col){let d='',row=0;
 for(let y=y0;y<=y1;y+=step/2,row++)for(let x=x0+(row%2?step/2:0);x<=x1;x+=step){
  const q=r((x-x0)/(x1-x0),(y-y0)/(y1-y0));
  if(q>.25)d+=`M${(x-q).toFixed(1)} ${y.toFixed(1)}a${q.toFixed(2)} ${q.toFixed(2)} 0 1 0 ${(2*q).toFixed(2)} 0a${q.toFixed(2)} ${q.toFixed(2)} 0 1 0 ${(-2*q).toFixed(2)} 0`}
 return path(d,col)}
// push each edge of a clockwise polygon outwards by its own width: that uneven border is what looks pen-drawn
function grow(p,w){const n=p.length,L=p.map((a,i)=>{const b=p[(i+1)%n],dx=b[0]-a[0],dy=b[1]-a[1],l=Math.hypot(dx,dy),o=w[i%w.length];return[a[0]+dy/l*o,a[1]-dx/l*o,dx,dy]});
 return p.map((_,i)=>{const A=L[(i+n-1)%n],B=L[i],d=A[2]*B[3]-A[3]*B[2],t=((B[0]-A[0])*B[3]-(B[1]-A[1])*B[2])/d;return[A[0]+A[2]*t,A[1]+A[3]*t]})}
const panel=(p,fill,pen,s='')=>poly(grow(p,pen),C.ink)+poly(p,fill)+clip(poly(p,C.ink),s);
function star(cx,cy,rx,ry,n,inner,rot=0,jit=0){const p=[];for(let i=0;i<n*2;i++){const a=rot+Math.PI*i/n,k=i%2?inner:1+jit*Math.sin(i*2.7+n)+(i%4==0?jit:0);p.push([cx+Math.cos(a)*rx*k,cy+Math.sin(a)*ry*k])}return p}
const rays=(cx,cy,list,col)=>list.map(([a,r0,r1,w])=>{a*=Math.PI/180;const c=Math.cos(a),s=Math.sin(a),e=w/2;return poly([[cx+c*r0,cy+s*r0],[cx+c*r1-s*e,cy+s*r1+c*e],[cx+c*r1+s*e,cy+s*r1-c*e]],col)}).join('');
