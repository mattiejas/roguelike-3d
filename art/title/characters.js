// The Skater and the Slime.

// White sock with two stripes, the first centred on (x, y).
const sock=(d,w,x,y,turn)=>limb(d,w,C.paper,C.shade)+g(`translate(${x} ${y}) rotate(${turn})`,poly([[-w/2,-4],[w/2,-4],[w/2,3],[-w/2,3]],C.pink)+poly([[-w/2,7],[w/2,7],[w/2,14],[-w/2,14]],C.blue));

// A quad skate, toe to the left, ankle at the origin, about 150 wide.
function skate(x,y,r,k=1,flip=1){
 const boot='M-26-66q30-9 60 0q-3 34 6 54q9 18 5 38h-132q-14-36 12-47 40-14 49-45z';
 const far=(cx,cy)=>oval(cx,cy,17,17,'#8E1A4D',K(5));
 const near=(cx,cy)=>oval(cx,cy,21,21,C.pink)+path(`M${cx-21} ${cy+3}a21 21 0 0 0 42 0q-21 11-42 0z`,C.pinkD)+oval(cx,cy,21,21,'none',K(6))+line(`M${cx-13} ${cy-5}q3-7 9-9`,4.5,C.paper)+oval(cx,cy,8,8,C.paper,K(4));
 const lace=d=>line(d,11)+line(d,4.6,C.pink);
 return g(`translate(${x} ${y}) rotate(${r}) scale(${k*flip} ${k})`,
  far(-40,54)+far(44,54)
  +path('M-92 34q-13 2-14 15 9 8 21 2l4-17z',C.red,K(5))
  +path('M-62 34l-8 18h22l8-18zM24 34l-6 18h22l4-18z','#6A6489',K(5))
  // tongue and pull tab stick out of the top
  +path('M-24-58q-16-16-9-30 16-4 24 24z',C.shade,K(5.5))+path('M28-60q2-18 14-17 8 6-1 22z',C.pink,K(5))
  +form(boot,C.paper,path('M4-80q-2 46 20 66 12 18 10 50h20v-120z',C.shade)+path('M-110 15q74 15 170-6v30h-170z',C.shade)+path('M-120 40V-50H-62Q-42 0-54 40z',C.yel,K(5))+path('M-120 9q40 14 71 6l-5 25h-66z',C.yelD)+line('M-84 1q5-7 14-8',5,'#FFF1B0'))
  +line('M-27-53q30-9 61-1',5)
  +lace('M-31-49L-8-42')+lace('M-42-37L-18-27')+lace('M-56-27L-32-12')
  +poly(star(20,2,15,15,5,.46,-1.45),C.pink,K(4))
  +path('M-98 24h148q7 0 7 7t-7 7h-148q-7 0-7-7t7-7z',C.cloth,K(5.5))+line('M-92 28h60',2.6,'#8C86B8')
  +near(-60,60)+near(28,60))}

const glove='M-28-20q28-14 52 0 12 20-2 40-26 12-48 0-14-20-2-40z';
const fist=form(glove,C.yel,path('M-34 8q30 10 66-6v34h-66z',C.yelD),'',5.5)+line('M-27-7q8-4 15 0M-29 6q8-3 15 1',4.5);
// two fingers up, thumb across, seen from the front
const peace=line('M-15-14L-28-62M8-16L18-66',32)+line('M-15-14L-28-62M8-16L18-66',21,C.yel)+line('M-32-60l2 6M13-64l-1 6',5,'#FFF1B0')
 +form('M-30-14Q-32-32-6-30T28-20Q36 8 22 24 0 36-20 24-34 8-30-14z',C.yel,path('M-34 10q34 12 70-8v40h-70z',C.yelD),'',5.5)
 +path('M25-16q-14-9-27 0-8 9 2 17 13 4 25-3',C.yel,K(5));
// flat on the floor, fingers to the left
const splat5='M2-4L-24-22M-2 2L-36-4M0 8L-30 16';
const splayed=line(splat5,29)+line(splat5,18,C.yel)+form('M-12-20Q12-26 24-10 32 8 18 22-2 30-16 16-22-4-12-20z',C.yel,path('M-30 8q28 10 66-8v34h-66z',C.yelD),'',5.5)+line('M-13-9l-6-4M-16 3l-6-1M-14 12l-6 2',18,C.yel);
// chunky toy blaster, muzzle to the left, grip at the origin
const blaster=form('M-8-8h32l9 58q-16 6-32 2z',C.cloth,path('M10-10h30v66h-30z',C.clothD))
 +form('M-86-44H22q14 0 16 14l2 24q-4 10-16 10h-96q-14 0-14-14z',C.blue,path('M-110-16h170v40h-170z',C.blueD)+line('M-68-35h38',6,'#A9E3F5'))
 +form('M-90-48q-10-6-20-4-7 26 0 56 10 2 20-4z',C.yel,path('M-120-14h40v26h-40z',C.yelD))+oval(-109,-24,8,26,C.ink,K(5))+oval(-108,-24,3.5,15,C.clothD)
 +path('M-10-44l8-16h22l6 16z',C.red,K(5.5))+line('M-30-40v30M-18-40v30',4.5)+oval(22,-24,5,5,C.yel,K(4));

// The helmet: a proper bowl with a rim, vents, a racing stripe and a few scrapes.
function helmet(){
 const D0='M-122-58Q-130-190 4-196 134-190 130-56 60-82 0-82T-122-58z';
 const vent=([x,y,r,k])=>g(`translate(${x} ${y}) rotate(${r}) scale(${k} 1)`,path('M-9-17Q0-24 9-17V15Q0 22-9 15z',C.ink)+line('M-3-10v18',3.5,C.cloth));
 return form(D0,C.yel,path('M52-210Q104-130 74-40H150V-210z',C.yelD)+path('M-36-210Q-62-130-54-60H4Q-10-140 14-210z',C.pink)+path('M-20-210Q-42-130-36-60H-18Q-28-140-2-210z',C.paper)+line('M-36-210Q-62-130-54-60M14-210Q-10-140 4-60',3.5,C.pinkD),dots(34,-186,96,-56,9,u=>u*4.5-.6,C.yelD),7)
  +[[-78,-122,-20,.8],[42,-146,16,1],[86,-116,34,.9]].map(vent).join('')
  +line('M-108-94q3-24 14-42',9,'#FFF1B0')+line('M-86-150l7-8',9,'#FFF1B0')
  +line('M14-112l17-8M20-102l10-5',4,C.yelD)
  +path('M-136-50Q-134-72-114-78 0-106 124-76 142-70 142-48 140-36 124-42 0-72-118-38-134-36-136-50z',C.red,K(7))+path('M126-60Q139-56 136-49 130-46 124-48 60-64 20-65 70-74 126-60z',C.redD)+line('M-120-58Q-60-78-20-80',5,C.redL)+line('M-6-81l8 0',5,C.redL)}

// The head, 260 wide, chin at y=120. Turned a little to the left.
function head(dizzy){
 const H='M-104-40Q-112-128 0-132 112-128 108-38 112-4 104 22 98 78 44 102 2 118-48 104-100 88-112 26-118-4-104-40z';
 const ear=(x,s)=>g(`translate(${x} 4) scale(${s} 1)`,form('M-6-22Q34-52 44-14 46 26-2 34z',C.skin,path('M-10 8q30 10 60-14v50h-60z',C.skinD))+line('M8-10q18-14 22 4-2 14-16 14',4.5));
 const eye=(x,y,rx,ry)=>oval(x,y,rx,ry,C.paper,K(5.5));
 const brow=d=>line(d,21)+line(d,11,C.pink);
 // hair flying out behind the ears
 let s=path('M60-70q56-2 100-44-8 30-26 46 24 0 46-14-28 50-74 60-30 4-46-20z',C.pink,K(6))+line('M100-40q24-6 40-24M108-24q18 0 32-8',4,C.pinkD)+ear(96,1.05)+ear(-100,-.8);
 s+=form(H,C.skin,path('M30-140Q86-60 60 20 34 80-40 112L120 130V-140z',C.skinD),dots(6,-30,78,110,9,(u,v)=>u*4-.6+Math.sin(v*3)*.6,C.skinD),6.5);
 if(dizzy){
  const swirl=(x,y,k)=>{let d='';for(let a=0;a<15.4;a+=.35)d+=(a?'L':'M')+(x+Math.cos(a+1)*a*k).toFixed(1)+' '+(y+Math.sin(a+1)*a*k*1.05).toFixed(1);return line(d,5)};
  s+=eye(-54,-10,34,36)+eye(22,-10,37,39)+swirl(-54,-10,1.75)+swirl(22,-10,1.95);
 }else{
  s+=eye(-56,-14,31,37)+eye(16,-14,35,41);
  // looking at you; the right lid at half mast
  s+=oval(-58,-7,14,19,C.ink)+oval(8,-3,15,20,C.ink)+oval(-63,-15,5.5,6,C.paper)+oval(2,-11,6,6.5,C.paper)+oval(-53,1,2.6,3,C.paper)+oval(14,6,2.8,3.2,C.paper);
  s+=path('M-20-16Q-20-56 16-56T52-16Q16-30-20-16z',C.skinD,K(5.5))+line('M-22-17Q16-31 54-17',8);
 }
 // nose, freckles, plaster
 s+=form('M-46 18q-2-22 20-24 24 0 26 20-2 18-24 18-20 0-22-14z',C.skinL,path('M-50 24q26 8 56-10v30h-56z',C.skinD),'',5.5)+line('M-34 8q4-6 10-6',4.5,C.paper);
 s+=[[70,26],[86,20],[82,36]].map(([x,y])=>oval(x,y,3.6,3.6,'#B93A1C')).join('');
 s+=g('translate(-84 42) rotate(-62)',path('M-22-9h44q8 0 8 9t-8 9h-44q-8 0-8-9t8-9z','#FFD9A8',K(4.5))+line('M-9-9v18M9-9v18',3)+oval(-3,-3,1.7,1.7,C.ink)+oval(4,3,1.7,1.7,C.ink));
 if(dizzy){
  s+=line('M-52 76q12-20 26-4t26-4 26-2 26 2',8)+path('M8 72q28-8 32 4 5 32-13 34-19-1-19-38z',C.pink,K(5.5))+line('M24 80l2 13',4);
  s+=path('M-104-36q-18-74 24-98-4 14 0 22 18-34 58-38-10 12-10 22 30-26 74-14-14 6-18 14 46-2 72 38-14-4-22-2 26 26 34 58-20-10-32-28-10 6-20-18-8 14-22 14 2-12-4-20-18 26-46 26 6-10 4-20-30 6-46 36-22-4-26 6z',C.pink,K(6.5))+line('M-62-92q14-22 34-32M0-100q22-16 44-14M58-78q14 2 26 14',4.5,C.pinkD);
  return s+brow('M-90-50Q-74-66-52-64')+brow('M12-68Q36-68 52-54')}
 // a smirk: shut on the left, wide open on the right, with a gap where a tooth used to be
 const M='M-34 66Q14 66 66 34 82 60 60 84 36 106 0 96-22 88-34 66z';
 s+=path(M,'#5B1230')+inside(M,path('M-14 108q20-36 74-22v30h-74z',C.pink)+line('M22 92l-6 12',4,C.pinkD)+path('M-40 58Q18 64 74 26L80 47Q34 80-20 84z',C.paper,K(4))+path('M4 58L26 50 34 80 8 88z','#5B1230',K(4))+line('M46 44l6 18',4))
  +line(M,6)+line('M57 31q12-3 19 8',6)+line('M-34 66q-14 0-22-9',6);
 // sideburn, and the strap, never done up
 s+=path('M-112-56q-8 36 4 66 3-18 11-24-1 10 4 17 12-26 9-59z',C.pink,K(5.5));
 const strap='M98-50Q116 6 104 50 98 84 122 98';
 s+=line(strap,18)+line(strap,8,C.cloth)+g('translate(130 104) rotate(34)',path('M-10-10h20q4 0 4 4v12q0 4-4 4h-20q-4 0-4-4v-12q0-4 4-4z',C.paper,K(5))+line('M2-3v6',4.5));
 return s+helmet()+brow('M-92-60Q-74-86-38-72')+brow('M-10-50Q24-60 56-34')}

function hero(){ // standing on y = 698
 const pad=(x,y,r,k)=>g(`translate(${x} ${y}) rotate(${r}) scale(${k})`,form('M-30-22Q0-36 30-22 38 4 24 24 0 34-24 24-38 4-30-22z',C.red,path('M6-40h40v80H0Q20 0 6-40z',C.redD)+line('M-22-14q4-6 12-8',4.5,C.redL),'',6/k)+line('M-12-4h24M-11 9h20',5/k));
  let s='';
 // trailing arm, giving a peace sign
 s+=limb('M400 352Q478 402 520 318',26,C.skin,C.skinD)+form('M372 318Q414 320 450 350 449 376 424 394 396 394 366 374z',C.blue,path('M360 356q40 28 100 6v40h-100z',C.blueD)+line('M441 336l-31 60',8,C.paper));
 s+=g('translate(528 278) rotate(18) scale(1.04)',peace);
 // back leg, pushing off
 s+=limb('M394 456L478 474',44,C.cloth,C.clothD)+sock('M480 478Q492 506 500 548',34,491,508,-16)+skate(520,590,-28,.92);
 // front leg, knee up, coming at you
 s+=sock('M222 444Q204 470 202 536',42,206,480,9)+skate(190,593,6,1.26);
 s+=form('M286 412Q346 440 406 410L484 446Q488 474 466 500L398 490 348 470 300 484 230 476Q206 446 230 414z',C.cloth,path('M356 420L500 420 480 510 384 500z',C.clothD)+path('M216 470Q290 476 348 456V500H216z',C.clothD));
 s+=pad(214,440,-24,1.02)+pad(490,476,34,.86);
 // gun arm, then the jersey over both sleeves
 s+=limb('M286 352Q196 402 150 340',28,C.skin,C.skinD)+form('M318 316Q264 320 238 348 232 378 250 400 292 398 322 376z',C.blue,path('M228 376q44 20 100-20v60h-100z',C.blueD)+line('M235 342l28 62',8,C.paper));
 s+=form('M286 314Q342 296 396 314 416 380 408 426 346 454 282 428 270 370 286 314z',C.blue,path('M366 300Q392 380 366 450L430 450V300z',C.blueD),dots(330,320,384,440,8,u=>u*4-.2,C.blueD)+path('M262 388Q340 414 424 382V408Q340 440 262 414z',C.yel,K(5))+path('M300 300q42 40 88 0v-14h-88z',C.paper,K(5)));
 s+=g('translate(140 318) rotate(10)',blaster)+g('translate(149 328) rotate(14) scale(1.02)',fist);
 return s+g('translate(322 200) rotate(-7) scale(1.12)',head())}

// A Slime, 200 wide, standing on y = 70.
function slime(face){const b='M-96 40C-112-30-78-92-2-92 76-92 110-30 98 40 92 66 64 54 48 64 30 78 12 58-8 66-30 78-46 56-66 62-88 66-94 56-96 40z';
 return form(b,C.pur,path('M-110 8Q0 46 110-2V90H-110z',C.purD),dots(-100,-30,104,44,9,(u,v)=>v*3.8,C.purD),6.5)+oval(-38,-66,20,8,C.purL,'transform="rotate(-24 -38 -66)"')+face}

// The end of a Run: face down, skates still spinning, and a Slime trying on the helmet. Floor at y = 400.
function crash(){
 let s=oval(316,398,302,17,C.ink,'opacity=".22"');
 // legs up in the air, wheels still going round
 s+=sock('M404 340Q444 300 436 200',34,438,262,-2);
 s+=sock('M420 362Q524 378 540 300',34,521,344,-146);
 s+=skate(438,170,196,.84)+skate(552,268,150,.84);
 s+=line('M362 92q0-28 24-40M379 98q0-14 10-22M524 122q12-22-2-42M628 186q12 18 4 40',5);
 // body on its belly
 s+=form('M372 300Q444 292 468 334 472 384 442 398L360 398z',C.cloth,path('M360 356h120v50h-120z',C.clothD)+line('M398 292l-8 112',8,C.paper),'',6.5);
 s+=form('M214 334Q280 274 378 296 392 344 380 398L220 398z',C.blue,path('M200 362Q300 378 400 350V406H200z',C.blueD)+path('M344 284Q360 340 350 402h20Q380 340 364 284z',C.yel,K(5)),'',6.5);
 // arms flat out, the far one under his chin
 s+=limb('M160 392Q100 408 66 384',26,C.skin,C.skinD)+g('translate(56 376) rotate(24) scale(.92)',splayed);
 s+=g('translate(154 284) rotate(-15) scale(.96 .92)',head(true));
 s+=limb('M262 372Q250 400 316 398',26,C.skin,C.skinD)+form('M238 336Q268 318 292 344 294 368 280 386 250 388 232 372z',C.blue,path('M226 366q40 14 72-14v44h-72z',C.blueD)+line('M236 368q22 16 44 14',7,C.paper));
 s+=g('translate(330 387) rotate(-6) scale(-.86 .86)',splayed);
 // the tooth he used to have
 s+=g('translate(200 400) rotate(24)',path('M-9-8q9-5 18 0 2 9-3 18-3-1-6-6-3 6-7 6-4-9-2-18z',C.paper,K(4)));
 // a Slime, very pleased with itself
 const B='M222 300Q208 214 268 194 340 186 374 220 396 256 394 300 388 320 354 314 340 334 322 316 294 326 274 314 236 324 222 300z';
 s+=form(B,C.pur,path('M206 278Q300 308 410 264V340H206z',C.purD),dots(212,236,400,290,8,(u,v)=>v*3.6,C.purD),6.5)+oval(234,266,5,11,C.purL,'transform="rotate(10 234 266)"');
 const lidded=(x,y)=>{const e=`<ellipse cx="${x}" cy="${y}" rx="17" ry="18"/>`;return oval(x,y,17,18,C.paper)+clip(e,oval(x-5,y+5,7.5,9.5,C.ink)+oval(x-8,y+3,2.4,2.4,C.paper)+path(`M${x-22} ${y-24}h44v23q-22-4-44 0z`,'#9A6BDD'))+oval(x,y,17,18,'none',K(5))+line(`M${x-19} ${y-1}q19-5 38 0`,6)};
 s+=lidded(282,254)+lidded(330,252)+line('M276 288Q312 304 344 278',6)+line('M339 272q9 0 11 9',5.5);
 s+=g('translate(306 232) rotate(9) scale(.64)',helmet());
 // stars going round
 return s+line('M40 214Q28 150 84 110T190 92',4.5)+[[37,174,14,.1],[84,110,21,.2],[190,92,16,.6]].map(([x,y,r,a])=>poly(star(x,y,r+7,r+7,5,.5,a),C.yel,K(5))).join('')}
