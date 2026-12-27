// Gold icons of the in-game Options and Statistics pages (own drawings).
// node iconos.js <output folder>
const {chromium}=require('playwright');
const S={
 audio:'<path d="M12 38h16l20-16v52L28 58H12z"/><path class="l" d="M58 36c7 7 7 17 0 24M67 27c13 12 13 30 0 42"/>',
 partida:'<path d="M14 12l10 3 42 44-7 7L17 23z"/><path d="M82 12l-10 3-42 44 7 7 42-43z"/><path d="M52 72l20-20 5 5-7 7 14 14-6 6-14-14-7 7zM44 72L24 52l-5 5 7 7-14 14 6 6 14-14 7 7z"/>',
 pantalla:'<path fill-rule="evenodd" d="M10 16h76v52H10zM18 24v36h60V24z"/><path d="M40 68h16l4 10h10v6H26v-6h10z"/><path d="M26 53l14-16 10 10 7-7 13 13z"/>',
 graficos:'<path fill-rule="evenodd" d="M48 12c22 0 38 14 38 32 0 13-9 18-19 18-9 0-13 1-13 7 0 5 4 7 0 12-2 3-6 3-10 3C24 82 10 67 10 48s16-36 38-36zM30 34a6 6 0 1 0 .1 0zM48 24a6 6 0 1 0 .1 0zM66 34a6 6 0 1 0 .1 0zM26 52a6 6 0 1 0 .1 0z"/>',
 teclas:'<path fill-rule="evenodd" d="M8 26h80v46H8zM16 34v7h8v-7zM30 34v7h8v-7zM44 34v7h8v-7zM58 34v7h8v-7zM72 34v7h8v-7zM16 46v7h8v-7zM30 46v7h8v-7zM44 46v7h8v-7zM58 46v7h8v-7zM72 46v7h8v-7zM26 58v7h44v-7z"/>',
 corona:'<path d="M12 28l18 18 18-30 18 30 18-18-8 42H20z"/><path d="M20 74h56v8H20z"/><circle cx="12" cy="25" r="5"/><circle cx="48" cy="13" r="5"/><circle cx="84" cy="25" r="5"/>',
 monedas:'<ellipse cx="36" cy="26" rx="24" ry="9"/><path d="M12 32c4 12 44 12 48 0v9c-4 12-44 12-48 0zM12 47c4 12 44 12 48 0v9c-4 12-44 12-48 0zM12 62c4 12 44 12 48 0v9c-4 12-44 12-48 0z"/><path d="M66 50c10 0 18 3 20 7-2 5-12 7-20 6zM66 68c8 1 18-1 20-5v8c-3 6-12 8-20 7z"/>',
 reloj:'<path d="M20 10h56v9H20zM20 77h56v9H20z"/><path fill-rule="evenodd" d="M26 22h44c0 14-7 20-16 26 9 6 16 12 16 26H26c0-14 7-20 16-26-9-6-16-12-16-26zM34 28c2 7 7 11 14 15 7-4 12-8 14-15z"/>',
 jugadores:'<circle cx="34" cy="30" r="14"/><path d="M10 80c0-20 8-32 24-32s24 12 24 32z"/><circle cx="66" cy="34" r="11"/><path d="M62 52c16-4 26 8 26 28H65c0-12-1-20-7-26z"/>',
 estrella:'<path d="M48 8l11 27 29 2-22 19 7 29-25-16-25 16 7-29L8 37l29-2z"/>',
 media:'<path d="M12 80V52h16v28zM40 80V34h16v46zM68 80V14h16v66z"/>',
 mapa:'<path d="M10 22l22-8v60l-22 8zM37 14l22 8v60l-22-8zM64 22l22-8v60l-22 8z"/>',
};
(async()=>{const b=await chromium.launch();const p=await b.newPage({viewport:{width:128,height:128}});
for(const[n,d]of Object.entries(S)){await p.setContent(`<body style="margin:0;background:transparent"><svg width="128" height="128" viewBox="0 0 96 96"><defs>
<linearGradient id="g" gradientUnits="userSpaceOnUse" x1="0" y1="8" x2="0" y2="88"><stop offset="0" stop-color="#fff0b8"/><stop offset=".5" stop-color="#dda850"/><stop offset="1" stop-color="#8f5a22"/></linearGradient>
<filter id="f" x="-20%" y="-20%" width="140%" height="140%"><feDropShadow dx="1.5" dy="2.5" stdDeviation="1.4" flood-color="#000" flood-opacity=".9"/></filter></defs>
<style>path,circle,ellipse{fill:url(#g);stroke:#3a220c;stroke-width:1.6;stroke-linejoin:round}.l{fill:none;stroke:url(#g);stroke-width:7;stroke-linecap:round}</style><g filter="url(#f)">${d}</g></svg>`);
await p.screenshot({path:`${process.argv[2]}/${n}.png`,omitBackground:true});}
await b.close()})();
