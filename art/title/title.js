// Lettering, the two small panels, and the list of images: draw function, then its box in 720p pixels.

const glyphs=(L,f,o='',dx=0,dy=0)=>L.map(([q,x,y,z,r])=>`<text transform="translate(${x+dx} ${y+dy}) rotate(${r})" font-family="${D}" font-size="${z}" fill="${f}" ${o}>${q}</text>`).join('');
// Letters are [character, x, y, size, turn]. Paper halo, ink depth with a coloured rim, ink line, fill, a shine on each letter
// and halftone below a slanted line: y at x=0 and rise per pixel.
function lettering(L,fill,{ink,halo,depth:[dx,dy],rim,shine,tone:[y0,rise,step],extra=()=>''}){
 const N=10,layer=(w,c,a,b)=>{let s='';for(let i=N;i>=0;i--){const t=a+(b-a)*i/N;s+=glyphs(L,c,K(w,c),dx*t,dy*t)+extra(w/2,c,dx*t,dy*t)}return s};
 const lit=L.map(l=>{const[,x,y,z,r]=l;return clip(glyphs([l],C.ink),g(`translate(${x} ${y}) rotate(${r})`,poly([[-z,-z*2],[z*2,-z*2],[z*2,-z*.62],[-z,-z*.5]],shine)))}).join('');
 const tone=dots(-20,-60,900,260,step,(u,v)=>Math.min(step*.36,(v*320-60-y0+rise*(u*920-20))*.075),rim);
 return layer(ink+halo*2,C.paper,0,1)+layer(ink,C.ink,0,1)+layer(3,rim,.3,.72)+glyphs(L,C.ink,K(ink*.72))+glyphs(L,fill)+lit+clip(glyphs(L,C.ink),tone)}

function logo(){
 const L=[['R',46,206,142,-9],['G',232,196,128,5],['U',319,186,134,-6],['E',409,184,130,3],['L',488,172,136,-7],['I',562,166,138,4],['K',622,165,146,-5],['E',716,154,152,5]];
 const wheel=(r,c,x,y)=>oval(180+x,158+y,46+r,46+r,c);
 return lettering(L,C.yel,{ink:17,halo:6,depth:[10,16],rim:C.org,extra:wheel,shine:'#FFF0A8',tone:[160,.068,9]})
  // the O is a skate wheel
  +g('translate(180 158)',oval(0,0,52,52,C.ink)+oval(0,0,46,46,C.pink)+path('M-46 0a46 46 0 0 0 92 0q-46 26-92 0z',C.pinkD)+line('M-35-13a37 37 0 0 1 21-22',7,C.paper)+line('M-4-38l3 0',7,C.paper)+oval(0,0,25,25,C.paper,K(6))
   +[0,72,144,216,288].map(a=>oval((15*Math.cos(a/57.3)).toFixed(1),(15*Math.sin(a/57.3)).toFixed(1),3.6,3.6,C.ink)).join('')+oval(0,0,7,7,C.org,K(4)))}
function threeD(){
 const at=(x,y,s)=>g(`translate(${42+x} ${140+y}) rotate(-7)`,s),word=(x,y,c)=>at(x,y,glyphs([['3',0,0,124,0],['D',70,0,124,0]],c));
 return panel(star(112,96,104,86,14,.78,.1,.07),C.paper,[5,7])+word(-7,2,'#28C6E8')+word(7,-2,C.red)+word(0,0,C.ink)}
const skrrrt=()=>lettering([['S',14,98,84,-10],['K',62,90,78,-3],['R',107,86,80,-10],['R',153,80,78,-2],['R',199,73,82,-10],['T',248,66,80,-4],['!',290,60,92,6]],C.pink,
 {ink:16,halo:6,depth:[4,8],rim:C.pinkD,shine:'#FF9DC2',tone:[72,.13,7]});
const faceplant=()=>lettering([['F',32,126,118,-8],['A',84,121,104,3],['C',150,114,106,-6],['E',213,109,102,4],['P',272,104,112,-5],['L',338,98,108,5],['A',394,92,106,-6],['N',459,86,108,4],['T',532,78,112,-5],['!',596,72,128,8]],C.red,
 {ink:18,halo:7,depth:[7,12],rim:C.redD,shine:'#FF8373',tone:[98,.094,8]});

function panelUhOh(){
 const R=[];for(let a=0;a<180;a+=9)R.push([a+180,80,340,10+Math.abs(Math.sin(a*7))*9]);
 const eye=x=>oval(x,-16,27,32,C.paper,K(6.5))+oval(x+3,-31,9.5,10,C.ink)+oval(x,-35,3,3,C.paper);
 return panel([[10,42],[236,20],[212,192],[8,196]],'#A9CC9E',[4,5,6,4.5],poly([[0,150],[240,136],[240,200],[0,200]],'#7FA586')+rays(112,150,R,'#86B98E')
  // the shadow of what is coming
  +oval(114,180,96,13,C.ink,'opacity=".4"')
  +g('translate(112 156) scale(.52)',slime(eye(-34)+eye(32)+line('M-24 34q8-13 16 0t16 0 16 0',6.5)+path('M74-66q-15 22-3 31 16-1 10-17z','#BFE8F5',K(5.5))+path('M-92-52q-13 18-3 26 13-1 9-14z','#BFE8F5',K(5.5))))
  +g('translate(136 66)',skate(0,0,-12,.66))+line('M50 74l-9-20M64 52l-6-15',4.5))}
// Squashed flat, about 340 wide, with the tracks of two wheels over it.
function flatSlime(){
 const b='M-60-44Q-34-64 0-54 38-66 64-43 96-54 114-29 142-34 146-14 176-20 178-3 176 12 154 9 166 22 150 30 134 36 122 27 112 48 86 38 72 58 44 43 34 47 32 60 26 74 16 62 14 46 2 46-24 60-46 42-74 56-92 37-120 46-130 27-150 34-158 22-160 12-148 8-178 8-176-8-170-20-148-13-142-34-112-29-98-54-60-44z';
 const track=d=>line(d,21,C.pinkD)+line(d,15,C.pink)+path(d,'none',`stroke="#FF9DC2" stroke-width="4" stroke-dasharray="9 7"`);
 return path(b,C.pur)+inside(b,path('M-190 20Q0 40 190 16V90H-190z',C.purD)+dots(-170,-14,170,32,8,(u,v)=>v*3.4,C.purD)+track('M-66-80Q-76 0-102 80')+track('M70-80Q82 0 110 80'))+line(b,6.5)
  +oval(-24,-41,18,5.5,C.purL,'transform="rotate(-7 -24 -41)"')
  +line('M-37-21l21 21M-16-21l-21 21M19-21l21 21M40-21l-21 21',8.5)+line('M-15 17q16-13 34 0',6)+path('M5 12q-1 25 11 25t7-23z',C.pink,K(5))+line('M13 18l1 8',3)}
function panelSplat(){
 const R=[];for(let a=0;a<360;a+=11)R.push([a,150+Math.abs(Math.sin(a*5))*50,700,14+Math.abs(Math.sin(a*3))*16]);
 const drop=(x,y,r,k)=>g(`translate(${x} ${y}) rotate(${r}) scale(${k})`,path('M-13 0Q-4-9 6-8 15-6 15 0T6 8Q-4 9-13 0z',C.pur,K(4.5/k))+line('M5-3l3 1',2.6/k,C.purL));
 return panel([[8,14],[606,-34],[606,196],[-16,196]],C.org,[4,5,6,4.5],dots(0,-40,610,200,11,(u,v)=>u<.47?0:Math.max(0,(v-.2)*5.5*Math.min(1,(u-.47)*6)),C.orgM)+rays(420,96,R,'#FFC65A')
   +poly(star(420,98,196,92,17,.72,.2,.1),C.yel,K(6))+g('translate(424 106) scale(.9)',flatSlime())
   +drop(404,30,-90,.8)+drop(507,2,-50,.85)+drop(574,167,35,.8)+drop(303,177,145,.7))
  +lettering([['S',14,172,72,-12],['P',58,162,68,-4],['L',103,156,70,-10],['A',140,150,68,-3],['T',184,142,72,-9],['!',229,134,82,6]],C.grn,{ink:14,halo:5,depth:[4,8],rim:C.grnD,shine:'#C2EE94',tone:[150,.15,7]})}

const IMAGES={
 arrow:[()=>path('M4.500 4.500L25.500 17 4.500 29.500z',C.ink,K(4)),0,0,30,34],
 logo:[()=>g('translate(14 1) rotate(.4) scale(.968)',logo()),25,29,819,210],
 three_d:[()=>g('scale(.86)',threeD()),-12,0,225,163],
 skrrrt:[()=>g('translate(3 1) rotate(-3) scale(.83)',skrrrt()),-1,-35,312,138],
 hero:[()=>g('rotate(-2) scale(.715)',hero()),20,-26,429,524],
 panel_uh_oh:[()=>g('translate(2.3 .9) scale(.975)',panelUhOh()),4,14,238,186],
 panel_splat:[panelSplat,-22,-42,634,246],
 crash:[()=>g('scale(.97)',crash()),8,43,617,363],
 faceplant:[()=>g('translate(6 -3) rotate(1.2) scale(.94)',faceplant()),11,-34,655,184],
};
