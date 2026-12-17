"use strict";(()=>{var Bo=Object.defineProperty;var ct=e=>{throw TypeError(e)};var qo=(e,t,o)=>t in e?Bo(e,t,{enumerable:!0,configurable:!0,writable:!0,value:o}):e[t]=o;var fe=(e,t,o)=>qo(e,typeof t!="symbol"?t+"":t,o),Ho=(e,t,o)=>t.has(e)||ct("Cannot "+o);var dt=(e,t,o)=>t.has(e)?ct("Cannot add the same private member more than once"):t instanceof WeakSet?t.add(e):t.set(e,o);var me=(e,t,o)=>(Ho(e,t,"access private method"),o);var Ze={inherit:"inherit",current:"currentcolor",transparent:"transparent",black:"#000",white:"#fff",slate:{50:"oklch(98.4% 0.003 247.858)",100:"oklch(96.8% 0.007 247.896)",200:"oklch(92.9% 0.013 255.508)",300:"oklch(86.9% 0.022 252.894)",400:"oklch(70.4% 0.04 256.788)",500:"oklch(55.4% 0.046 257.417)",600:"oklch(44.6% 0.043 257.281)",700:"oklch(37.2% 0.044 257.287)",800:"oklch(27.9% 0.041 260.031)",900:"oklch(20.8% 0.042 265.755)",950:"oklch(12.9% 0.042 264.695)"},gray:{50:"oklch(98.5% 0.002 247.839)",100:"oklch(96.7% 0.003 264.542)",200:"oklch(92.8% 0.006 264.531)",300:"oklch(87.2% 0.01 258.338)",400:"oklch(70.7% 0.022 261.325)",500:"oklch(55.1% 0.027 264.364)",600:"oklch(44.6% 0.03 256.802)",700:"oklch(37.3% 0.034 259.733)",800:"oklch(27.8% 0.033 256.848)",900:"oklch(21% 0.034 264.665)",950:"oklch(13% 0.028 261.692)"},zinc:{50:"oklch(98.5% 0 0)",100:"oklch(96.7% 0.001 286.375)",200:"oklch(92% 0.004 286.32)",300:"oklch(87.1% 0.006 286.286)",400:"oklch(70.5% 0.015 286.067)",500:"oklch(55.2% 0.016 285.938)",600:"oklch(44.2% 0.017 285.786)",700:"oklch(37% 0.013 285.805)",800:"oklch(27.4% 0.006 286.033)",900:"oklch(21% 0.006 285.885)",950:"oklch(14.1% 0.005 285.823)"},neutral:{50:"oklch(98.5% 0 0)",100:"oklch(97% 0 0)",200:"oklch(92.2% 0 0)",300:"oklch(87% 0 0)",400:"oklch(70.8% 0 0)",500:"oklch(55.6% 0 0)",600:"oklch(43.9% 0 0)",700:"oklch(37.1% 0 0)",800:"oklch(26.9% 0 0)",900:"oklch(20.5% 0 0)",950:"oklch(14.5% 0 0)"},stone:{50:"oklch(98.5% 0.001 106.423)",100:"oklch(97% 0.001 106.424)",200:"oklch(92.3% 0.003 48.717)",300:"oklch(86.9% 0.005 56.366)",400:"oklch(70.9% 0.01 56.259)",500:"oklch(55.3% 0.013 58.071)",600:"oklch(44.4% 0.011 73.639)",700:"oklch(37.4% 0.01 67.558)",800:"oklch(26.8% 0.007 34.298)",900:"oklch(21.6% 0.006 56.043)",950:"oklch(14.7% 0.004 49.25)"},red:{50:"oklch(97.1% 0.013 17.38)",100:"oklch(93.6% 0.032 17.717)",200:"oklch(88.5% 0.062 18.334)",300:"oklch(80.8% 0.114 19.571)",400:"oklch(70.4% 0.191 22.216)",500:"oklch(63.7% 0.237 25.331)",600:"oklch(57.7% 0.245 27.325)",700:"oklch(50.5% 0.213 27.518)",800:"oklch(44.4% 0.177 26.899)",900:"oklch(39.6% 0.141 25.723)",950:"oklch(25.8% 0.092 26.042)"},orange:{50:"oklch(98% 0.016 73.684)",100:"oklch(95.4% 0.038 75.164)",200:"oklch(90.1% 0.076 70.697)",300:"oklch(83.7% 0.128 66.29)",400:"oklch(75% 0.183 55.934)",500:"oklch(70.5% 0.213 47.604)",600:"oklch(64.6% 0.222 41.116)",700:"oklch(55.3% 0.195 38.402)",800:"oklch(47% 0.157 37.304)",900:"oklch(40.8% 0.123 38.172)",950:"oklch(26.6% 0.079 36.259)"},amber:{50:"oklch(98.7% 0.022 95.277)",100:"oklch(96.2% 0.059 95.617)",200:"oklch(92.4% 0.12 95.746)",300:"oklch(87.9% 0.169 91.605)",400:"oklch(82.8% 0.189 84.429)",500:"oklch(76.9% 0.188 70.08)",600:"oklch(66.6% 0.179 58.318)",700:"oklch(55.5% 0.163 48.998)",800:"oklch(47.3% 0.137 46.201)",900:"oklch(41.4% 0.112 45.904)",950:"oklch(27.9% 0.077 45.635)"},yellow:{50:"oklch(98.7% 0.026 102.212)",100:"oklch(97.3% 0.071 103.193)",200:"oklch(94.5% 0.129 101.54)",300:"oklch(90.5% 0.182 98.111)",400:"oklch(85.2% 0.199 91.936)",500:"oklch(79.5% 0.184 86.047)",600:"oklch(68.1% 0.162 75.834)",700:"oklch(55.4% 0.135 66.442)",800:"oklch(47.6% 0.114 61.907)",900:"oklch(42.1% 0.095 57.708)",950:"oklch(28.6% 0.066 53.813)"},lime:{50:"oklch(98.6% 0.031 120.757)",100:"oklch(96.7% 0.067 122.328)",200:"oklch(93.8% 0.127 124.321)",300:"oklch(89.7% 0.196 126.665)",400:"oklch(84.1% 0.238 128.85)",500:"oklch(76.8% 0.233 130.85)",600:"oklch(64.8% 0.2 131.684)",700:"oklch(53.2% 0.157 131.589)",800:"oklch(45.3% 0.124 130.933)",900:"oklch(40.5% 0.101 131.063)",950:"oklch(27.4% 0.072 132.109)"},green:{50:"oklch(98.2% 0.018 155.826)",100:"oklch(96.2% 0.044 156.743)",200:"oklch(92.5% 0.084 155.995)",300:"oklch(87.1% 0.15 154.449)",400:"oklch(79.2% 0.209 151.711)",500:"oklch(72.3% 0.219 149.579)",600:"oklch(62.7% 0.194 149.214)",700:"oklch(52.7% 0.154 150.069)",800:"oklch(44.8% 0.119 151.328)",900:"oklch(39.3% 0.095 152.535)",950:"oklch(26.6% 0.065 152.934)"},emerald:{50:"oklch(97.9% 0.021 166.113)",100:"oklch(95% 0.052 163.051)",200:"oklch(90.5% 0.093 164.15)",300:"oklch(84.5% 0.143 164.978)",400:"oklch(76.5% 0.177 163.223)",500:"oklch(69.6% 0.17 162.48)",600:"oklch(59.6% 0.145 163.225)",700:"oklch(50.8% 0.118 165.612)",800:"oklch(43.2% 0.095 166.913)",900:"oklch(37.8% 0.077 168.94)",950:"oklch(26.2% 0.051 172.552)"},teal:{50:"oklch(98.4% 0.014 180.72)",100:"oklch(95.3% 0.051 180.801)",200:"oklch(91% 0.096 180.426)",300:"oklch(85.5% 0.138 181.071)",400:"oklch(77.7% 0.152 181.912)",500:"oklch(70.4% 0.14 182.503)",600:"oklch(60% 0.118 184.704)",700:"oklch(51.1% 0.096 186.391)",800:"oklch(43.7% 0.078 188.216)",900:"oklch(38.6% 0.063 188.416)",950:"oklch(27.7% 0.046 192.524)"},cyan:{50:"oklch(98.4% 0.019 200.873)",100:"oklch(95.6% 0.045 203.388)",200:"oklch(91.7% 0.08 205.041)",300:"oklch(86.5% 0.127 207.078)",400:"oklch(78.9% 0.154 211.53)",500:"oklch(71.5% 0.143 215.221)",600:"oklch(60.9% 0.126 221.723)",700:"oklch(52% 0.105 223.128)",800:"oklch(45% 0.085 224.283)",900:"oklch(39.8% 0.07 227.392)",950:"oklch(30.2% 0.056 229.695)"},sky:{50:"oklch(97.7% 0.013 236.62)",100:"oklch(95.1% 0.026 236.824)",200:"oklch(90.1% 0.058 230.902)",300:"oklch(82.8% 0.111 230.318)",400:"oklch(74.6% 0.16 232.661)",500:"oklch(68.5% 0.169 237.323)",600:"oklch(58.8% 0.158 241.966)",700:"oklch(50% 0.134 242.749)",800:"oklch(44.3% 0.11 240.79)",900:"oklch(39.1% 0.09 240.876)",950:"oklch(29.3% 0.066 243.157)"},blue:{50:"oklch(97% 0.014 254.604)",100:"oklch(93.2% 0.032 255.585)",200:"oklch(88.2% 0.059 254.128)",300:"oklch(80.9% 0.105 251.813)",400:"oklch(70.7% 0.165 254.624)",500:"oklch(62.3% 0.214 259.815)",600:"oklch(54.6% 0.245 262.881)",700:"oklch(48.8% 0.243 264.376)",800:"oklch(42.4% 0.199 265.638)",900:"oklch(37.9% 0.146 265.522)",950:"oklch(28.2% 0.091 267.935)"},indigo:{50:"oklch(96.2% 0.018 272.314)",100:"oklch(93% 0.034 272.788)",200:"oklch(87% 0.065 274.039)",300:"oklch(78.5% 0.115 274.713)",400:"oklch(67.3% 0.182 276.935)",500:"oklch(58.5% 0.233 277.117)",600:"oklch(51.1% 0.262 276.966)",700:"oklch(45.7% 0.24 277.023)",800:"oklch(39.8% 0.195 277.366)",900:"oklch(35.9% 0.144 278.697)",950:"oklch(25.7% 0.09 281.288)"},violet:{50:"oklch(96.9% 0.016 293.756)",100:"oklch(94.3% 0.029 294.588)",200:"oklch(89.4% 0.057 293.283)",300:"oklch(81.1% 0.111 293.571)",400:"oklch(70.2% 0.183 293.541)",500:"oklch(60.6% 0.25 292.717)",600:"oklch(54.1% 0.281 293.009)",700:"oklch(49.1% 0.27 292.581)",800:"oklch(43.2% 0.232 292.759)",900:"oklch(38% 0.189 293.745)",950:"oklch(28.3% 0.141 291.089)"},purple:{50:"oklch(97.7% 0.014 308.299)",100:"oklch(94.6% 0.033 307.174)",200:"oklch(90.2% 0.063 306.703)",300:"oklch(82.7% 0.119 306.383)",400:"oklch(71.4% 0.203 305.504)",500:"oklch(62.7% 0.265 303.9)",600:"oklch(55.8% 0.288 302.321)",700:"oklch(49.6% 0.265 301.924)",800:"oklch(43.8% 0.218 303.724)",900:"oklch(38.1% 0.176 304.987)",950:"oklch(29.1% 0.149 302.717)"},fuchsia:{50:"oklch(97.7% 0.017 320.058)",100:"oklch(95.2% 0.037 318.852)",200:"oklch(90.3% 0.076 319.62)",300:"oklch(83.3% 0.145 321.434)",400:"oklch(74% 0.238 322.16)",500:"oklch(66.7% 0.295 322.15)",600:"oklch(59.1% 0.293 322.896)",700:"oklch(51.8% 0.253 323.949)",800:"oklch(45.2% 0.211 324.591)",900:"oklch(40.1% 0.17 325.612)",950:"oklch(29.3% 0.136 325.661)"},pink:{50:"oklch(97.1% 0.014 343.198)",100:"oklch(94.8% 0.028 342.258)",200:"oklch(89.9% 0.061 343.231)",300:"oklch(82.3% 0.12 346.018)",400:"oklch(71.8% 0.202 349.761)",500:"oklch(65.6% 0.241 354.308)",600:"oklch(59.2% 0.249 0.584)",700:"oklch(52.5% 0.223 3.958)",800:"oklch(45.9% 0.187 3.815)",900:"oklch(40.8% 0.153 2.432)",950:"oklch(28.4% 0.109 3.907)"},rose:{50:"oklch(96.9% 0.015 12.422)",100:"oklch(94.1% 0.03 12.58)",200:"oklch(89.2% 0.058 10.001)",300:"oklch(81% 0.117 11.638)",400:"oklch(71.2% 0.194 13.428)",500:"oklch(64.5% 0.246 16.439)",600:"oklch(58.6% 0.253 17.585)",700:"oklch(51.4% 0.222 16.935)",800:"oklch(45.5% 0.188 13.697)",900:"oklch(41% 0.159 10.272)",950:"oklch(27.1% 0.105 12.094)"}};var Yo=new Set(["black","silver","gray","white","maroon","red","purple","fuchsia","green","lime","olive","yellow","navy","blue","teal","aqua","aliceblue","antiquewhite","aqua","aquamarine","azure","beige","bisque","black","blanchedalmond","blue","blueviolet","brown","burlywood","cadetblue","chartreuse","chocolate","coral","cornflowerblue","cornsilk","crimson","cyan","darkblue","darkcyan","darkgoldenrod","darkgray","darkgreen","darkgrey","darkkhaki","darkmagenta","darkolivegreen","darkorange","darkorchid","darkred","darksalmon","darkseagreen","darkslateblue","darkslategray","darkslategrey","darkturquoise","darkviolet","deeppink","deepskyblue","dimgray","dimgrey","dodgerblue","firebrick","floralwhite","forestgreen","fuchsia","gainsboro","ghostwhite","gold","goldenrod","gray","green","greenyellow","grey","honeydew","hotpink","indianred","indigo","ivory","khaki","lavender","lavenderblush","lawngreen","lemonchiffon","lightblue","lightcoral","lightcyan","lightgoldenrodyellow","lightgray","lightgreen","lightgrey","lightpink","lightsalmon","lightseagreen","lightskyblue","lightslategray","lightslategrey","lightsteelblue","lightyellow","lime","limegreen","linen","magenta","maroon","mediumaquamarine","mediumblue","mediumorchid","mediumpurple","mediumseagreen","mediumslateblue","mediumspringgreen","mediumturquoise","mediumvioletred","midnightblue","mintcream","mistyrose","moccasin","navajowhite","navy","oldlace","olive","olivedrab","orange","orangered","orchid","palegoldenrod","palegreen","paleturquoise","palevioletred","papayawhip","peachpuff","peru","pink","plum","powderblue","purple","rebeccapurple","red","rosybrown","royalblue","saddlebrown","salmon","sandybrown","seagreen","seashell","sienna","silver","skyblue","slateblue","slategray","slategrey","snow","springgreen","steelblue","tan","teal","thistle","tomato","turquoise","violet","wheat","white","whitesmoke","yellow","yellowgreen","transparent","currentcolor","canvas","canvastext","linktext","visitedtext","activetext","buttonface","buttontext","buttonborder","field","fieldtext","highlight","highlighttext","selecteditem","selecteditemtext","mark","marktext","graytext","accentcolor","accentcolortext"]),Go=/^(rgba?|hsla?|hwb|color|(ok)?(lab|lch)|light-dark|color-mix)\(/i;function Xo(e){return e.charCodeAt(0)===35||Go.test(e)||Yo.has(e.toLowerCase())}var On=["calc","min","max","clamp","mod","rem","sin","cos","tan","asin","acos","atan","atan2","pow","sqrt","hypot","log","exp","round"];function en(e){return e.indexOf("(")!==-1&&On.some(t=>e.includes(`${t}(`))}function pt(e){if(!On.some(s=>e.includes(s)))return e;let t="",o=[],n=null,r=null;for(let s=0;s<e.length;s++){let i=e.charCodeAt(s);if(i>=48&&i<=57||n!==null&&(i===37||i>=97&&i<=122||i>=65&&i<=90)?n=s:(r=n,n=null),i===40){t+=e[s];let u=s;for(let d=s-1;d>=0;d--){let f=e.charCodeAt(d);if(f>=48&&f<=57)u=d;else if(f>=97&&f<=122)u=d;else break}let c=e.slice(u,s);if(On.includes(c)){o.unshift(!0);continue}else if(o[0]&&c===""){o.unshift(!0);continue}o.unshift(!1);continue}else if(i===41)t+=e[s],o.shift();else if(i===44&&o[0]){t+=", ";continue}else{if(i===32&&o[0]&&t.charCodeAt(t.length-1)===32)continue;if((i===43||i===42||i===47||i===45)&&o[0]){let u=t.trimEnd(),c=u.charCodeAt(u.length-1),d=u.charCodeAt(u.length-2),f=e.charCodeAt(s+1);if((c===101||c===69)&&d>=48&&d<=57){t+=e[s];continue}else if(c===43||c===42||c===47||c===45){t+=e[s];continue}else if(c===40||c===44){t+=e[s];continue}else e.charCodeAt(s-1)===32?t+=`${e[s]} `:c>=48&&c<=57||f>=48&&f<=57||c===41||f===40||f===43||f===42||f===47||f===45||r!==null&&r===s-1?t+=` ${e[s]} `:t+=e[s]}else t+=e[s]}}return t}var Je=new Uint8Array(256);function L(e,t){let o=0,n=[],r=0,s=e.length,i=t.charCodeAt(0);for(let u=0;u<s;u++){let c=e.charCodeAt(u);if(o===0&&c===i){n.push(e.slice(r,u)),r=u+1;continue}switch(c){case 92:u+=1;break;case 39:case 34:for(;++u<s;){let d=e.charCodeAt(u);if(d===92){u+=1;continue}if(d===c)break}break;case 40:Je[o]=41,o++;break;case 91:Je[o]=93,o++;break;case 123:Je[o]=125,o++;break;case 93:case 125:case 41:o>0&&c===Je[o-1]&&o--;break}}return n.push(e.slice(r)),n}var Zo={color:Xo,length:Ve,percentage:Kn,ratio:dr,number:mt,integer:T,url:ft,position:pr,"bg-size":fr,"line-width":Qo,image:tr,"family-name":rr,"generic-name":or,"absolute-size":ir,"relative-size":lr,angle:kr,vector:vr};function X(e,t){if(e.startsWith("var("))return null;for(let o of t)if(Zo[o]?.(e))return o;return null}var Jo=/^url\(.*\)$/;function ft(e){return Jo.test(e)}function Qo(e){return L(e," ").every(t=>Ve(t)||mt(t)||t==="thin"||t==="medium"||t==="thick")}var er=/^(?:element|image|cross-fade|image-set)\(/,nr=/^(repeating-)?(conic|linear|radial)-gradient\(/;function tr(e){let t=0;for(let o of L(e,","))if(!o.startsWith("var(")){if(ft(o)){t+=1;continue}if(nr.test(o)){t+=1;continue}if(er.test(o)){t+=1;continue}return!1}return t>0}function or(e){return e==="serif"||e==="sans-serif"||e==="monospace"||e==="cursive"||e==="fantasy"||e==="system-ui"||e==="ui-serif"||e==="ui-sans-serif"||e==="ui-monospace"||e==="ui-rounded"||e==="math"||e==="emoji"||e==="fangsong"}function rr(e){let t=0;for(let o of L(e,",")){let n=o.charCodeAt(0);if(n>=48&&n<=57)return!1;o.startsWith("var(")||(t+=1)}return t>0}function ir(e){return e==="xx-small"||e==="x-small"||e==="small"||e==="medium"||e==="large"||e==="x-large"||e==="xx-large"||e==="xxx-large"}function lr(e){return e==="larger"||e==="smaller"}var ge=/[+-]?\d*\.?\d+(?:[eE][+-]?\d+)?/,ar=new RegExp(`^${ge.source}$`);function mt(e){return ar.test(e)||en(e)}var sr=new RegExp(`^${ge.source}%$`);function Kn(e){return sr.test(e)||en(e)}var cr=new RegExp(`^${ge.source}s*/s*${ge.source}$`);function dr(e){return cr.test(e)||en(e)}var ur=["cm","mm","Q","in","pc","pt","px","em","ex","ch","rem","lh","rlh","vw","vh","vmin","vmax","vb","vi","svw","svh","lvw","lvh","dvw","dvh","cqw","cqh","cqi","cqb","cqmin","cqmax"],hr=new RegExp(`^${ge.source}(${ur.join("|")})$`);function Ve(e){return hr.test(e)||en(e)}function pr(e){let t=0;for(let o of L(e," ")){if(o==="center"||o==="top"||o==="right"||o==="bottom"||o==="left"){t+=1;continue}if(!o.startsWith("var(")){if(Ve(o)||Kn(o)){t+=1;continue}return!1}}return t>0}function fr(e){let t=0;for(let o of L(e,",")){if(o==="cover"||o==="contain"){t+=1;continue}let n=L(o," ");if(n.length!==1&&n.length!==2)return!1;if(n.every(r=>r==="auto"||Ve(r)||Kn(r))){t+=1;continue}}return t>0}var mr=["deg","rad","grad","turn"],gr=new RegExp(`^${ge.source}(${mr.join("|")})$`);function kr(e){return gr.test(e)}var br=new RegExp(`^${ge.source} +${ge.source} +${ge.source}$`);function vr(e){return br.test(e)}function T(e){let t=Number(e);return Number.isInteger(t)&&t>=0&&String(t)===String(e)}function Un(e){let t=Number(e);return Number.isInteger(t)&&t>0&&String(t)===String(e)}function ue(e){return gt(e,.25)}function nn(e){return gt(e,.25)}function gt(e,t){let o=Number(e);return o>=0&&o%t===0&&String(o)===String(e)}function Se(e){return{__BARE_VALUE__:e}}var se=Se(e=>{if(T(e.value))return e.value}),ne=Se(e=>{if(T(e.value))return`${e.value}%`}),we=Se(e=>{if(T(e.value))return`${e.value}px`}),ut=Se(e=>{if(T(e.value))return`${e.value}ms`}),Qe=Se(e=>{if(T(e.value))return`${e.value}deg`}),wr=Se(e=>{if(e.fraction===null)return;let[t,o]=L(e.fraction,"/");if(!(!T(t)||!T(o)))return e.fraction}),ht=Se(e=>{if(T(Number(e.value)))return`repeat(${e.value}, minmax(0, 1fr))`}),kt={accentColor:({theme:e})=>e("colors"),animation:{none:"none",spin:"spin 1s linear infinite",ping:"ping 1s cubic-bezier(0, 0, 0.2, 1) infinite",pulse:"pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite",bounce:"bounce 1s infinite"},aria:{busy:'busy="true"',checked:'checked="true"',disabled:'disabled="true"',expanded:'expanded="true"',hidden:'hidden="true"',pressed:'pressed="true"',readonly:'readonly="true"',required:'required="true"',selected:'selected="true"'},aspectRatio:{auto:"auto",square:"1 / 1",video:"16 / 9",...wr},backdropBlur:({theme:e})=>e("blur"),backdropBrightness:({theme:e})=>({...e("brightness"),...ne}),backdropContrast:({theme:e})=>({...e("contrast"),...ne}),backdropGrayscale:({theme:e})=>({...e("grayscale"),...ne}),backdropHueRotate:({theme:e})=>({...e("hueRotate"),...Qe}),backdropInvert:({theme:e})=>({...e("invert"),...ne}),backdropOpacity:({theme:e})=>({...e("opacity"),...ne}),backdropSaturate:({theme:e})=>({...e("saturate"),...ne}),backdropSepia:({theme:e})=>({...e("sepia"),...ne}),backgroundColor:({theme:e})=>e("colors"),backgroundImage:{none:"none","gradient-to-t":"linear-gradient(to top, var(--tw-gradient-stops))","gradient-to-tr":"linear-gradient(to top right, var(--tw-gradient-stops))","gradient-to-r":"linear-gradient(to right, var(--tw-gradient-stops))","gradient-to-br":"linear-gradient(to bottom right, var(--tw-gradient-stops))","gradient-to-b":"linear-gradient(to bottom, var(--tw-gradient-stops))","gradient-to-bl":"linear-gradient(to bottom left, var(--tw-gradient-stops))","gradient-to-l":"linear-gradient(to left, var(--tw-gradient-stops))","gradient-to-tl":"linear-gradient(to top left, var(--tw-gradient-stops))"},backgroundOpacity:({theme:e})=>e("opacity"),backgroundPosition:{bottom:"bottom",center:"center",left:"left","left-bottom":"left bottom","left-top":"left top",right:"right","right-bottom":"right bottom","right-top":"right top",top:"top"},backgroundSize:{auto:"auto",cover:"cover",contain:"contain"},blur:{0:"0",none:"",sm:"4px",DEFAULT:"8px",md:"12px",lg:"16px",xl:"24px","2xl":"40px","3xl":"64px"},borderColor:({theme:e})=>({DEFAULT:"currentcolor",...e("colors")}),borderOpacity:({theme:e})=>e("opacity"),borderRadius:{none:"0px",sm:"0.125rem",DEFAULT:"0.25rem",md:"0.375rem",lg:"0.5rem",xl:"0.75rem","2xl":"1rem","3xl":"1.5rem",full:"9999px"},borderSpacing:({theme:e})=>e("spacing"),borderWidth:{DEFAULT:"1px",0:"0px",2:"2px",4:"4px",8:"8px",...we},boxShadow:{sm:"0 1px 2px 0 rgb(0 0 0 / 0.05)",DEFAULT:"0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1)",md:"0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1)",lg:"0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1)",xl:"0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1)","2xl":"0 25px 50px -12px rgb(0 0 0 / 0.25)",inner:"inset 0 2px 4px 0 rgb(0 0 0 / 0.05)",none:"none"},boxShadowColor:({theme:e})=>e("colors"),brightness:{0:"0",50:".5",75:".75",90:".9",95:".95",100:"1",105:"1.05",110:"1.1",125:"1.25",150:"1.5",200:"2",...ne},caretColor:({theme:e})=>e("colors"),colors:()=>({...Ze}),columns:{auto:"auto",1:"1",2:"2",3:"3",4:"4",5:"5",6:"6",7:"7",8:"8",9:"9",10:"10",11:"11",12:"12","3xs":"16rem","2xs":"18rem",xs:"20rem",sm:"24rem",md:"28rem",lg:"32rem",xl:"36rem","2xl":"42rem","3xl":"48rem","4xl":"56rem","5xl":"64rem","6xl":"72rem","7xl":"80rem",...se},container:{},content:{none:"none"},contrast:{0:"0",50:".5",75:".75",100:"1",125:"1.25",150:"1.5",200:"2",...ne},cursor:{auto:"auto",default:"default",pointer:"pointer",wait:"wait",text:"text",move:"move",help:"help","not-allowed":"not-allowed",none:"none","context-menu":"context-menu",progress:"progress",cell:"cell",crosshair:"crosshair","vertical-text":"vertical-text",alias:"alias",copy:"copy","no-drop":"no-drop",grab:"grab",grabbing:"grabbing","all-scroll":"all-scroll","col-resize":"col-resize","row-resize":"row-resize","n-resize":"n-resize","e-resize":"e-resize","s-resize":"s-resize","w-resize":"w-resize","ne-resize":"ne-resize","nw-resize":"nw-resize","se-resize":"se-resize","sw-resize":"sw-resize","ew-resize":"ew-resize","ns-resize":"ns-resize","nesw-resize":"nesw-resize","nwse-resize":"nwse-resize","zoom-in":"zoom-in","zoom-out":"zoom-out"},divideColor:({theme:e})=>e("borderColor"),divideOpacity:({theme:e})=>e("borderOpacity"),divideWidth:({theme:e})=>({...e("borderWidth"),...we}),dropShadow:{sm:"0 1px 1px rgb(0 0 0 / 0.05)",DEFAULT:["0 1px 2px rgb(0 0 0 / 0.1)","0 1px 1px rgb(0 0 0 / 0.06)"],md:["0 4px 3px rgb(0 0 0 / 0.07)","0 2px 2px rgb(0 0 0 / 0.06)"],lg:["0 10px 8px rgb(0 0 0 / 0.04)","0 4px 3px rgb(0 0 0 / 0.1)"],xl:["0 20px 13px rgb(0 0 0 / 0.03)","0 8px 5px rgb(0 0 0 / 0.08)"],"2xl":"0 25px 25px rgb(0 0 0 / 0.15)",none:"0 0 #0000"},fill:({theme:e})=>e("colors"),flex:{1:"1 1 0%",auto:"1 1 auto",initial:"0 1 auto",none:"none"},flexBasis:({theme:e})=>({auto:"auto","1/2":"50%","1/3":"33.333333%","2/3":"66.666667%","1/4":"25%","2/4":"50%","3/4":"75%","1/5":"20%","2/5":"40%","3/5":"60%","4/5":"80%","1/6":"16.666667%","2/6":"33.333333%","3/6":"50%","4/6":"66.666667%","5/6":"83.333333%","1/12":"8.333333%","2/12":"16.666667%","3/12":"25%","4/12":"33.333333%","5/12":"41.666667%","6/12":"50%","7/12":"58.333333%","8/12":"66.666667%","9/12":"75%","10/12":"83.333333%","11/12":"91.666667%",full:"100%",...e("spacing")}),flexGrow:{0:"0",DEFAULT:"1",...se},flexShrink:{0:"0",DEFAULT:"1",...se},fontFamily:{sans:["ui-sans-serif","system-ui","sans-serif",'"Apple Color Emoji"','"Segoe UI Emoji"','"Segoe UI Symbol"','"Noto Color Emoji"'],serif:["ui-serif","Georgia","Cambria",'"Times New Roman"',"Times","serif"],mono:["ui-monospace","SFMono-Regular","Menlo","Monaco","Consolas",'"Liberation Mono"','"Courier New"',"monospace"]},fontSize:{xs:["0.75rem",{lineHeight:"1rem"}],sm:["0.875rem",{lineHeight:"1.25rem"}],base:["1rem",{lineHeight:"1.5rem"}],lg:["1.125rem",{lineHeight:"1.75rem"}],xl:["1.25rem",{lineHeight:"1.75rem"}],"2xl":["1.5rem",{lineHeight:"2rem"}],"3xl":["1.875rem",{lineHeight:"2.25rem"}],"4xl":["2.25rem",{lineHeight:"2.5rem"}],"5xl":["3rem",{lineHeight:"1"}],"6xl":["3.75rem",{lineHeight:"1"}],"7xl":["4.5rem",{lineHeight:"1"}],"8xl":["6rem",{lineHeight:"1"}],"9xl":["8rem",{lineHeight:"1"}]},fontWeight:{thin:"100",extralight:"200",light:"300",normal:"400",medium:"500",semibold:"600",bold:"700",extrabold:"800",black:"900"},gap:({theme:e})=>e("spacing"),gradientColorStops:({theme:e})=>e("colors"),gradientColorStopPositions:{"0%":"0%","5%":"5%","10%":"10%","15%":"15%","20%":"20%","25%":"25%","30%":"30%","35%":"35%","40%":"40%","45%":"45%","50%":"50%","55%":"55%","60%":"60%","65%":"65%","70%":"70%","75%":"75%","80%":"80%","85%":"85%","90%":"90%","95%":"95%","100%":"100%",...ne},grayscale:{0:"0",DEFAULT:"100%",...ne},gridAutoColumns:{auto:"auto",min:"min-content",max:"max-content",fr:"minmax(0, 1fr)"},gridAutoRows:{auto:"auto",min:"min-content",max:"max-content",fr:"minmax(0, 1fr)"},gridColumn:{auto:"auto","span-1":"span 1 / span 1","span-2":"span 2 / span 2","span-3":"span 3 / span 3","span-4":"span 4 / span 4","span-5":"span 5 / span 5","span-6":"span 6 / span 6","span-7":"span 7 / span 7","span-8":"span 8 / span 8","span-9":"span 9 / span 9","span-10":"span 10 / span 10","span-11":"span 11 / span 11","span-12":"span 12 / span 12","span-full":"1 / -1"},gridColumnEnd:{auto:"auto",1:"1",2:"2",3:"3",4:"4",5:"5",6:"6",7:"7",8:"8",9:"9",10:"10",11:"11",12:"12",13:"13",...se},gridColumnStart:{auto:"auto",1:"1",2:"2",3:"3",4:"4",5:"5",6:"6",7:"7",8:"8",9:"9",10:"10",11:"11",12:"12",13:"13",...se},gridRow:{auto:"auto","span-1":"span 1 / span 1","span-2":"span 2 / span 2","span-3":"span 3 / span 3","span-4":"span 4 / span 4","span-5":"span 5 / span 5","span-6":"span 6 / span 6","span-7":"span 7 / span 7","span-8":"span 8 / span 8","span-9":"span 9 / span 9","span-10":"span 10 / span 10","span-11":"span 11 / span 11","span-12":"span 12 / span 12","span-full":"1 / -1"},gridRowEnd:{auto:"auto",1:"1",2:"2",3:"3",4:"4",5:"5",6:"6",7:"7",8:"8",9:"9",10:"10",11:"11",12:"12",13:"13",...se},gridRowStart:{auto:"auto",1:"1",2:"2",3:"3",4:"4",5:"5",6:"6",7:"7",8:"8",9:"9",10:"10",11:"11",12:"12",13:"13",...se},gridTemplateColumns:{none:"none",subgrid:"subgrid",1:"repeat(1, minmax(0, 1fr))",2:"repeat(2, minmax(0, 1fr))",3:"repeat(3, minmax(0, 1fr))",4:"repeat(4, minmax(0, 1fr))",5:"repeat(5, minmax(0, 1fr))",6:"repeat(6, minmax(0, 1fr))",7:"repeat(7, minmax(0, 1fr))",8:"repeat(8, minmax(0, 1fr))",9:"repeat(9, minmax(0, 1fr))",10:"repeat(10, minmax(0, 1fr))",11:"repeat(11, minmax(0, 1fr))",12:"repeat(12, minmax(0, 1fr))",...ht},gridTemplateRows:{none:"none",subgrid:"subgrid",1:"repeat(1, minmax(0, 1fr))",2:"repeat(2, minmax(0, 1fr))",3:"repeat(3, minmax(0, 1fr))",4:"repeat(4, minmax(0, 1fr))",5:"repeat(5, minmax(0, 1fr))",6:"repeat(6, minmax(0, 1fr))",7:"repeat(7, minmax(0, 1fr))",8:"repeat(8, minmax(0, 1fr))",9:"repeat(9, minmax(0, 1fr))",10:"repeat(10, minmax(0, 1fr))",11:"repeat(11, minmax(0, 1fr))",12:"repeat(12, minmax(0, 1fr))",...ht},height:({theme:e})=>({auto:"auto","1/2":"50%","1/3":"33.333333%","2/3":"66.666667%","1/4":"25%","2/4":"50%","3/4":"75%","1/5":"20%","2/5":"40%","3/5":"60%","4/5":"80%","1/6":"16.666667%","2/6":"33.333333%","3/6":"50%","4/6":"66.666667%","5/6":"83.333333%",full:"100%",screen:"100vh",svh:"100svh",lvh:"100lvh",dvh:"100dvh",min:"min-content",max:"max-content",fit:"fit-content",...e("spacing")}),hueRotate:{0:"0deg",15:"15deg",30:"30deg",60:"60deg",90:"90deg",180:"180deg",...Qe},inset:({theme:e})=>({auto:"auto","1/2":"50%","1/3":"33.333333%","2/3":"66.666667%","1/4":"25%","2/4":"50%","3/4":"75%",full:"100%",...e("spacing")}),invert:{0:"0",DEFAULT:"100%",...ne},keyframes:{spin:{to:{transform:"rotate(360deg)"}},ping:{"75%, 100%":{transform:"scale(2)",opacity:"0"}},pulse:{"50%":{opacity:".5"}},bounce:{"0%, 100%":{transform:"translateY(-25%)",animationTimingFunction:"cubic-bezier(0.8,0,1,1)"},"50%":{transform:"none",animationTimingFunction:"cubic-bezier(0,0,0.2,1)"}}},letterSpacing:{tighter:"-0.05em",tight:"-0.025em",normal:"0em",wide:"0.025em",wider:"0.05em",widest:"0.1em"},lineHeight:{none:"1",tight:"1.25",snug:"1.375",normal:"1.5",relaxed:"1.625",loose:"2",3:".75rem",4:"1rem",5:"1.25rem",6:"1.5rem",7:"1.75rem",8:"2rem",9:"2.25rem",10:"2.5rem"},listStyleType:{none:"none",disc:"disc",decimal:"decimal"},listStyleImage:{none:"none"},margin:({theme:e})=>({auto:"auto",...e("spacing")}),lineClamp:{1:"1",2:"2",3:"3",4:"4",5:"5",6:"6",...se},maxHeight:({theme:e})=>({none:"none",full:"100%",screen:"100vh",svh:"100svh",lvh:"100lvh",dvh:"100dvh",min:"min-content",max:"max-content",fit:"fit-content",...e("spacing")}),maxWidth:({theme:e})=>({none:"none",xs:"20rem",sm:"24rem",md:"28rem",lg:"32rem",xl:"36rem","2xl":"42rem","3xl":"48rem","4xl":"56rem","5xl":"64rem","6xl":"72rem","7xl":"80rem",full:"100%",min:"min-content",max:"max-content",fit:"fit-content",prose:"65ch",...e("spacing")}),minHeight:({theme:e})=>({full:"100%",screen:"100vh",svh:"100svh",lvh:"100lvh",dvh:"100dvh",min:"min-content",max:"max-content",fit:"fit-content",...e("spacing")}),minWidth:({theme:e})=>({full:"100%",min:"min-content",max:"max-content",fit:"fit-content",...e("spacing")}),objectPosition:{bottom:"bottom",center:"center",left:"left","left-bottom":"left bottom","left-top":"left top",right:"right","right-bottom":"right bottom","right-top":"right top",top:"top"},opacity:{0:"0",5:"0.05",10:"0.1",15:"0.15",20:"0.2",25:"0.25",30:"0.3",35:"0.35",40:"0.4",45:"0.45",50:"0.5",55:"0.55",60:"0.6",65:"0.65",70:"0.7",75:"0.75",80:"0.8",85:"0.85",90:"0.9",95:"0.95",100:"1",...ne},order:{first:"-9999",last:"9999",none:"0",1:"1",2:"2",3:"3",4:"4",5:"5",6:"6",7:"7",8:"8",9:"9",10:"10",11:"11",12:"12",...se},outlineColor:({theme:e})=>e("colors"),outlineOffset:{0:"0px",1:"1px",2:"2px",4:"4px",8:"8px",...we},outlineWidth:{0:"0px",1:"1px",2:"2px",4:"4px",8:"8px",...we},padding:({theme:e})=>e("spacing"),placeholderColor:({theme:e})=>e("colors"),placeholderOpacity:({theme:e})=>e("opacity"),ringColor:({theme:e})=>({DEFAULT:"currentcolor",...e("colors")}),ringOffsetColor:({theme:e})=>e("colors"),ringOffsetWidth:{0:"0px",1:"1px",2:"2px",4:"4px",8:"8px",...we},ringOpacity:({theme:e})=>({DEFAULT:"0.5",...e("opacity")}),ringWidth:{DEFAULT:"3px",0:"0px",1:"1px",2:"2px",4:"4px",8:"8px",...we},rotate:{0:"0deg",1:"1deg",2:"2deg",3:"3deg",6:"6deg",12:"12deg",45:"45deg",90:"90deg",180:"180deg",...Qe},saturate:{0:"0",50:".5",100:"1",150:"1.5",200:"2",...ne},scale:{0:"0",50:".5",75:".75",90:".9",95:".95",100:"1",105:"1.05",110:"1.1",125:"1.25",150:"1.5",...ne},screens:{sm:"40rem",md:"48rem",lg:"64rem",xl:"80rem","2xl":"96rem"},scrollMargin:({theme:e})=>e("spacing"),scrollPadding:({theme:e})=>e("spacing"),sepia:{0:"0",DEFAULT:"100%",...ne},skew:{0:"0deg",1:"1deg",2:"2deg",3:"3deg",6:"6deg",12:"12deg",...Qe},space:({theme:e})=>e("spacing"),spacing:{px:"1px",0:"0px",.5:"0.125rem",1:"0.25rem",1.5:"0.375rem",2:"0.5rem",2.5:"0.625rem",3:"0.75rem",3.5:"0.875rem",4:"1rem",5:"1.25rem",6:"1.5rem",7:"1.75rem",8:"2rem",9:"2.25rem",10:"2.5rem",11:"2.75rem",12:"3rem",14:"3.5rem",16:"4rem",20:"5rem",24:"6rem",28:"7rem",32:"8rem",36:"9rem",40:"10rem",44:"11rem",48:"12rem",52:"13rem",56:"14rem",60:"15rem",64:"16rem",72:"18rem",80:"20rem",96:"24rem"},stroke:({theme:e})=>({none:"none",...e("colors")}),strokeWidth:{0:"0",1:"1",2:"2",...se},supports:{},data:{},textColor:({theme:e})=>e("colors"),textDecorationColor:({theme:e})=>e("colors"),textDecorationThickness:{auto:"auto","from-font":"from-font",0:"0px",1:"1px",2:"2px",4:"4px",8:"8px",...we},textIndent:({theme:e})=>e("spacing"),textOpacity:({theme:e})=>e("opacity"),textUnderlineOffset:{auto:"auto",0:"0px",1:"1px",2:"2px",4:"4px",8:"8px",...we},transformOrigin:{center:"center",top:"top","top-right":"top right",right:"right","bottom-right":"bottom right",bottom:"bottom","bottom-left":"bottom left",left:"left","top-left":"top left"},transitionDelay:{0:"0s",75:"75ms",100:"100ms",150:"150ms",200:"200ms",300:"300ms",500:"500ms",700:"700ms",1e3:"1000ms",...ut},transitionDuration:{DEFAULT:"150ms",0:"0s",75:"75ms",100:"100ms",150:"150ms",200:"200ms",300:"300ms",500:"500ms",700:"700ms",1e3:"1000ms",...ut},transitionProperty:{none:"none",all:"all",DEFAULT:"color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, opacity, box-shadow, transform, filter, backdrop-filter",colors:"color, background-color, border-color, outline-color, text-decoration-color, fill, stroke",opacity:"opacity",shadow:"box-shadow",transform:"transform"},transitionTimingFunction:{DEFAULT:"cubic-bezier(0.4, 0, 0.2, 1)",linear:"linear",in:"cubic-bezier(0.4, 0, 1, 1)",out:"cubic-bezier(0, 0, 0.2, 1)","in-out":"cubic-bezier(0.4, 0, 0.2, 1)"},translate:({theme:e})=>({"1/2":"50%","1/3":"33.333333%","2/3":"66.666667%","1/4":"25%","2/4":"50%","3/4":"75%",full:"100%",...e("spacing")}),size:({theme:e})=>({auto:"auto","1/2":"50%","1/3":"33.333333%","2/3":"66.666667%","1/4":"25%","2/4":"50%","3/4":"75%","1/5":"20%","2/5":"40%","3/5":"60%","4/5":"80%","1/6":"16.666667%","2/6":"33.333333%","3/6":"50%","4/6":"66.666667%","5/6":"83.333333%","1/12":"8.333333%","2/12":"16.666667%","3/12":"25%","4/12":"33.333333%","5/12":"41.666667%","6/12":"50%","7/12":"58.333333%","8/12":"66.666667%","9/12":"75%","10/12":"83.333333%","11/12":"91.666667%",full:"100%",min:"min-content",max:"max-content",fit:"fit-content",...e("spacing")}),width:({theme:e})=>({auto:"auto","1/2":"50%","1/3":"33.333333%","2/3":"66.666667%","1/4":"25%","2/4":"50%","3/4":"75%","1/5":"20%","2/5":"40%","3/5":"60%","4/5":"80%","1/6":"16.666667%","2/6":"33.333333%","3/6":"50%","4/6":"66.666667%","5/6":"83.333333%","1/12":"8.333333%","2/12":"16.666667%","3/12":"25%","4/12":"33.333333%","5/12":"41.666667%","6/12":"50%","7/12":"58.333333%","8/12":"66.666667%","9/12":"75%","10/12":"83.333333%","11/12":"91.666667%",full:"100%",screen:"100vw",svw:"100svw",lvw:"100lvw",dvw:"100dvw",min:"min-content",max:"max-content",fit:"fit-content",...e("spacing")}),willChange:{auto:"auto",scroll:"scroll-position",contents:"contents",transform:"transform"},zIndex:{auto:"auto",0:"0",10:"10",20:"20",30:"30",40:"40",50:"50",...se}};var xr="4.1.17",Me=92,tn=47,on=42,bt=34,vt=39,yr=58,sn=59,ce=10,vn=13,_e=32,We=9,wt=123,Fn=125,Ln=40,xt=41,$r=91,zr=93,yt=45,Mn=64,Sr=33;function Zn(e,t){let o=t?.from?{file:t.from,code:e}:null;e[0]==="\uFEFF"&&(e=" "+e.slice(1));let n=[],r=[],s=[],i=null,u=null,c="",d="",f=0,p;for(let h=0;h<e.length;h++){let b=e.charCodeAt(h);if(!(b===vn&&(p=e.charCodeAt(h+1),p===ce)))if(b===Me)c===""&&(f=h),c+=e.slice(h,h+2),h+=1;else if(b===tn&&e.charCodeAt(h+1)===on){let g=h;for(let $=h+2;$<e.length;$++)if(p=e.charCodeAt($),p===Me)$+=1;else if(p===on&&e.charCodeAt($+1)===tn){h=$+1;break}let w=e.slice(g,h+1);if(w.charCodeAt(2)===Sr){let $=yo(w.slice(2,-2));r.push($),o&&($.src=[o,g,h+1],$.dst=[o,g,h+1])}}else if(b===vt||b===bt){let g=$t(e,h,b);c+=e.slice(h,g+1),h=g}else{if((b===_e||b===ce||b===We)&&(p=e.charCodeAt(h+1))&&(p===_e||p===ce||p===We||p===vn&&(p=e.charCodeAt(h+2))&&p==ce))continue;if(b===ce){if(c.length===0)continue;p=c.charCodeAt(c.length-1),p!==_e&&p!==ce&&p!==We&&(c+=" ")}else if(b===yt&&e.charCodeAt(h+1)===yt&&c.length===0){let g="",w=h,$=-1;for(let y=h+2;y<e.length;y++)if(p=e.charCodeAt(y),p===Me)y+=1;else if(p===vt||p===bt)y=$t(e,y,p);else if(p===tn&&e.charCodeAt(y+1)===on){for(let x=y+2;x<e.length;x++)if(p=e.charCodeAt(x),p===Me)x+=1;else if(p===on&&e.charCodeAt(x+1)===tn){y=x+1;break}}else if($===-1&&p===yr)$=c.length+y-w;else if(p===sn&&g.length===0){c+=e.slice(w,y),h=y;break}else if(p===Ln)g+=")";else if(p===$r)g+="]";else if(p===wt)g+="}";else if((p===Fn||e.length-1===y)&&g.length===0){h=y-1,c+=e.slice(w,y);break}else(p===xt||p===zr||p===Fn)&&g.length>0&&e[y]===g[g.length-1]&&(g=g.slice(0,-1));let A=_n(c,$);if(!A)throw new Error("Invalid custom property, expected a value");o&&(A.src=[o,w,h],A.dst=[o,w,h]),i?i.nodes.push(A):n.push(A),c=""}else if(b===sn&&c.charCodeAt(0)===Mn)u=cn(c),o&&(u.src=[o,f,h],u.dst=[o,f,h]),i?i.nodes.push(u):n.push(u),c="",u=null;else if(b===sn&&d[d.length-1]!==")"){let g=_n(c);if(!g){if(c.length===0)continue;throw new Error(`Invalid declaration: \`${c.trim()}\``)}o&&(g.src=[o,f,h],g.dst=[o,f,h]),i?i.nodes.push(g):n.push(g),c=""}else if(b===wt&&d[d.length-1]!==")")d+="}",u=J(c.trim()),o&&(u.src=[o,f,h],u.dst=[o,f,h]),i&&i.nodes.push(u),s.push(i),i=u,c="",u=null;else if(b===Fn&&d[d.length-1]!==")"){if(d==="")throw new Error("Missing opening {");if(d=d.slice(0,-1),c.length>0)if(c.charCodeAt(0)===Mn)u=cn(c),o&&(u.src=[o,f,h],u.dst=[o,f,h]),i?i.nodes.push(u):n.push(u),c="",u=null;else{let w=c.indexOf(":");if(i){let $=_n(c,w);if(!$)throw new Error(`Invalid declaration: \`${c.trim()}\``);o&&($.src=[o,f,h],$.dst=[o,f,h]),i.nodes.push($)}}let g=s.pop()??null;g===null&&i&&n.push(i),i=g,c="",u=null}else if(b===Ln)d+=")",c+="(";else if(b===xt){if(d[d.length-1]!==")")throw new Error("Missing opening (");d=d.slice(0,-1),c+=")"}else{if(c.length===0&&(b===_e||b===ce||b===We))continue;c===""&&(f=h),c+=String.fromCharCode(b)}}}if(c.charCodeAt(0)===Mn){let h=cn(c);o&&(h.src=[o,f,e.length],h.dst=[o,f,e.length]),n.push(h)}if(d.length>0&&i){if(i.kind==="rule")throw new Error(`Missing closing } at ${i.selector}`);if(i.kind==="at-rule")throw new Error(`Missing closing } at ${i.name} ${i.params}`)}return r.length>0?r.concat(n):n}function cn(e,t=[]){let o=e,n="";for(let r=5;r<e.length;r++){let s=e.charCodeAt(r);if(s===_e||s===We||s===Ln){o=e.slice(0,r),n=e.slice(r);break}}return q(o.trim(),n.trim(),t)}function _n(e,t=e.indexOf(":")){if(t===-1)return null;let o=e.indexOf("!important",t+1);return l(e.slice(0,t).trim(),e.slice(t+1,o===-1?e.length:o).trim(),o!==-1)}function $t(e,t,o){let n;for(let r=t+1;r<e.length;r++)if(n=e.charCodeAt(r),n===Me)r+=1;else{if(n===o)return r;if(n===sn&&(e.charCodeAt(r+1)===ce||e.charCodeAt(r+1)===vn&&e.charCodeAt(r+2)===ce))throw new Error(`Unterminated string: ${e.slice(t,r+1)+String.fromCharCode(o)}`);if(n===ce||n===vn&&e.charCodeAt(r+1)===ce)throw new Error(`Unterminated string: ${e.slice(t,r)+String.fromCharCode(o)}`)}return t}function Cn(e){if(arguments.length===0)throw new TypeError("`CSS.escape` requires an argument.");let t=String(e),o=t.length,n=-1,r,s="",i=t.charCodeAt(0);if(o===1&&i===45)return"\\"+t;for(;++n<o;){if(r=t.charCodeAt(n),r===0){s+="\uFFFD";continue}if(r>=1&&r<=31||r===127||n===0&&r>=48&&r<=57||n===1&&r>=48&&r<=57&&i===45){s+="\\"+r.toString(16)+" ";continue}if(r>=128||r===45||r===95||r>=48&&r<=57||r>=65&&r<=90||r>=97&&r<=122){s+=t.charAt(n);continue}s+="\\"+t.charAt(n)}return s}function wn(e){return e.replace(/\\([\dA-Fa-f]{1,6}[\t\n\f\r ]?|[\S\s])/g,t=>t.length>2?String.fromCodePoint(Number.parseInt(t.slice(1).trim(),16)):t[1])}var wo=new Map([["--font",["--font-weight","--font-size"]],["--inset",["--inset-shadow","--inset-ring"]],["--text",["--text-color","--text-decoration-color","--text-decoration-thickness","--text-indent","--text-shadow","--text-underline-offset"]],["--grid-column",["--grid-column-start","--grid-column-end"]],["--grid-row",["--grid-row-start","--grid-row-end"]]]);function zt(e,t){return(wo.get(t)??[]).some(o=>e===o||e.startsWith(`${o}-`))}var te,Dn,dn,un,vo,Ar=(vo=class{constructor(e=new Map,t=new Set([])){dt(this,te);fe(this,"prefix",null);this.values=e,this.keyframes=t}get size(){return this.values.size}add(e,t,o=0,n){if(e.endsWith("-*")){if(t!=="initial")throw new Error(`Invalid theme value \`${t}\` for namespace \`${e}\``);e==="--*"?this.values.clear():this.clearNamespace(e.slice(0,-2),0)}if(o&4){let r=this.values.get(e);if(r&&!(r.options&4))return}t==="initial"?this.values.delete(e):this.values.set(e,{value:t,options:o,src:n})}keysInNamespaces(e){let t=[];for(let o of e){let n=`${o}-`;for(let r of this.values.keys())r.startsWith(n)&&r.indexOf("--",2)===-1&&(zt(r,o)||t.push(r.slice(n.length)))}return t}get(e){for(let t of e){let o=this.values.get(t);if(o)return o.value}return null}hasDefault(e){return(this.getOptions(e)&4)===4}getOptions(e){return e=wn(me(this,te,Dn).call(this,e)),this.values.get(e)?.options??0}entries(){return this.prefix?Array.from(this.values,e=>(e[0]=this.prefixKey(e[0]),e)):this.values.entries()}prefixKey(e){return this.prefix?`--${this.prefix}-${e.slice(2)}`:e}clearNamespace(e,t){let o=wo.get(e)??[];e:for(let n of this.values.keys())if(n.startsWith(e)){if(t!==0&&(this.getOptions(n)&t)!==t)continue;for(let r of o)if(n.startsWith(r))continue e;this.values.delete(n)}}markUsedVariable(e){let t=wn(me(this,te,Dn).call(this,e)),o=this.values.get(t);if(!o)return!1;let n=o.options&16;return o.options|=16,!n}resolve(e,t,o=0){let n=me(this,te,dn).call(this,e,t);if(!n)return null;let r=this.values.get(n);return(o|r.options)&1?r.value:me(this,te,un).call(this,n)}resolveValue(e,t){let o=me(this,te,dn).call(this,e,t);return o?this.values.get(o).value:null}resolveWith(e,t,o=[]){let n=me(this,te,dn).call(this,e,t);if(!n)return null;let r={};for(let i of o){let u=`${n}${i}`,c=this.values.get(u);c&&(c.options&1?r[i]=c.value:r[i]=me(this,te,un).call(this,u))}let s=this.values.get(n);return s.options&1?[s.value,r]:[me(this,te,un).call(this,n),r]}namespace(e){let t=new Map,o=`${e}-`;for(let[n,r]of this.values)n===e?t.set(null,r.value):n.startsWith(`${o}-`)?t.set(n.slice(e.length),r.value):n.startsWith(o)&&t.set(n.slice(o.length),r.value);return t}addKeyframes(e){this.keyframes.add(e)}getKeyframes(){return Array.from(this.keyframes)}},te=new WeakSet,Dn=function(e){return this.prefix?`--${e.slice(3+this.prefix.length)}`:e},dn=function(e,t){for(let o of t){let n=e!==null?`${o}-${e}`:o;if(!this.values.has(n))if(e!==null&&e.includes(".")){if(n=`${o}-${e.replaceAll(".","_")}`,!this.values.has(n))continue}else continue;if(!zt(n,o))return n}return null},un=function(e){let t=this.values.get(e);if(!t)return null;let o=null;return t.options&2&&(o=t.value),`var(${Cn(this.prefixKey(e))}${o?`, ${o}`:""})`},vo),W=class extends Map{constructor(e){super(),this.factory=e}get(e){let t=super.get(e);return t===void 0&&(t=this.factory(e,this),this.set(e,t)),t}};function de(e){return{kind:"word",value:e}}function Cr(e,t){return{kind:"function",value:e,nodes:t}}function jr(e){return{kind:"separator",value:e}}function G(e){let t="";for(let o of e)switch(o.kind){case"word":case"separator":{t+=o.value;break}case"function":t+=o.value+"("+G(o.nodes)+")"}return t}var St=92,Er=41,At=58,Ct=44,Vr=34,jt=61,Et=62,Vt=60,Tt=10,Tr=40,Rr=39,Nr=47,Rt=32,Nt=9;function Y(e){e=e.replaceAll(`\r
`,`
`);let t=[],o=[],n=null,r="",s;for(let i=0;i<e.length;i++){let u=e.charCodeAt(i);switch(u){case St:{r+=e[i]+e[i+1],i++;break}case Nr:{if(r.length>0){let d=de(r);n?n.nodes.push(d):t.push(d),r=""}let c=de(e[i]);n?n.nodes.push(c):t.push(c);break}case At:case Ct:case jt:case Et:case Vt:case Tt:case Rt:case Nt:{if(r.length>0){let p=de(r);n?n.nodes.push(p):t.push(p),r=""}let c=i,d=i+1;for(;d<e.length&&(s=e.charCodeAt(d),!(s!==At&&s!==Ct&&s!==jt&&s!==Et&&s!==Vt&&s!==Tt&&s!==Rt&&s!==Nt));d++);i=d-1;let f=jr(e.slice(c,d));n?n.nodes.push(f):t.push(f);break}case Rr:case Vr:{let c=i;for(let d=i+1;d<e.length;d++)if(s=e.charCodeAt(d),s===St)d+=1;else if(s===u){i=d;break}r+=e.slice(c,i+1);break}case Tr:{let c=Cr(r,[]);r="",n?n.nodes.push(c):t.push(c),o.push(c),n=c;break}case Er:{let c=o.pop();if(r.length>0){let d=de(r);c?.nodes.push(d),r=""}o.length>0?n=o[o.length-1]:n=null;break}default:r+=String.fromCharCode(u)}}return r.length>0&&t.push(de(r)),t}var In=(e=>(e[e.Continue=0]="Continue",e[e.Skip=1]="Skip",e[e.Stop=2]="Stop",e[e.Replace=3]="Replace",e[e.ReplaceSkip=4]="ReplaceSkip",e[e.ReplaceStop=5]="ReplaceStop",e))(In||{}),R={Continue:{kind:0},Skip:{kind:1},Stop:{kind:2},Replace:e=>({kind:3,nodes:Array.isArray(e)?e:[e]}),ReplaceSkip:e=>({kind:4,nodes:Array.isArray(e)?e:[e]}),ReplaceStop:e=>({kind:5,nodes:Array.isArray(e)?e:[e]})};function F(e,t){typeof t=="function"?Ot(e,t):Ot(e,t.enter,t.exit)}function Ot(e,t=()=>R.Continue,o=()=>R.Continue){let n=[[e,0,null]],r={parent:null,depth:0,path(){let s=[];for(let i=1;i<n.length;i++){let u=n[i][2];u&&s.push(u)}return s}};for(;n.length>0;){let s=n.length-1,i=n[s],u=i[0],c=i[1],d=i[2];if(c>=u.length){n.pop();continue}if(r.parent=d,r.depth=s,c>=0){let b=u[c],g=t(b,r)??R.Continue;switch(g.kind){case 0:{b.nodes&&b.nodes.length>0&&n.push([b.nodes,0,b]),i[1]=~c;continue}case 2:return;case 1:{i[1]=~c;continue}case 3:{u.splice(c,1,...g.nodes);continue}case 5:{u.splice(c,1,...g.nodes);return}case 4:{u.splice(c,1,...g.nodes),i[1]+=g.nodes.length;continue}default:throw new Error(`Invalid \`WalkAction.${In[g.kind]??`Unknown(${g.kind})`}\` in enter.`)}}let f=~c,p=u[f],h=o(p,r)??R.Continue;switch(h.kind){case 0:i[1]=f+1;continue;case 2:return;case 3:{u.splice(f,1,...h.nodes),i[1]=f+h.nodes.length;continue}case 5:{u.splice(f,1,...h.nodes);return}case 4:{u.splice(f,1,...h.nodes),i[1]=f+h.nodes.length;continue}default:throw new Error(`Invalid \`WalkAction.${In[h.kind]??`Unknown(${h.kind})`}\` in exit.`)}}}function xo(e){let t=[];return F(Y(e),o=>{if(!(o.kind!=="function"||o.value!=="var"))return F(o.nodes,n=>{n.kind!=="word"||n.value[0]!=="-"||n.value[1]!=="-"||t.push(n.value)}),R.Skip}),t}var Or=64;function H(e,t=[]){return{kind:"rule",selector:e,nodes:t}}function q(e,t="",o=[]){return{kind:"at-rule",name:e,params:t,nodes:o}}function J(e,t=[]){return e.charCodeAt(0)===Or?cn(e,t):H(e,t)}function l(e,t,o=!1){return{kind:"declaration",property:e,value:t,important:o}}function yo(e){return{kind:"comment",value:e}}function Ce(e,t){return{kind:"context",context:e,nodes:t}}function B(e){return{kind:"at-root",nodes:e}}function oe(e){switch(e.kind){case"rule":return{kind:e.kind,selector:e.selector,nodes:e.nodes.map(oe),src:e.src,dst:e.dst};case"at-rule":return{kind:e.kind,name:e.name,params:e.params,nodes:e.nodes.map(oe),src:e.src,dst:e.dst};case"at-root":return{kind:e.kind,nodes:e.nodes.map(oe),src:e.src,dst:e.dst};case"context":return{kind:e.kind,context:{...e.context},nodes:e.nodes.map(oe),src:e.src,dst:e.dst};case"declaration":return{kind:e.kind,property:e.property,value:e.value,important:e.important,src:e.src,dst:e.dst};case"comment":return{kind:e.kind,value:e.value,src:e.src,dst:e.dst};default:throw new Error(`Unknown node kind: ${e.kind}`)}}function Jn(e){return{depth:e.depth,get context(){let t={};for(let o of e.path())o.kind==="context"&&Object.assign(t,o.context);return Object.defineProperty(this,"context",{value:t}),t},get parent(){let t=this.path().pop()??null;return Object.defineProperty(this,"parent",{value:t}),t},path(){return e.path().filter(t=>t.kind!=="context")}}}function Le(e,t,o=3){let n=[],r=new Set,s=new W(()=>new Set),i=new W(()=>new Set),u=new Set,c=new Set,d=[],f=[],p=new W(()=>new Set);function h(g,w,$={},A=0){if(g.kind==="declaration"){if(g.property==="--tw-sort"||g.value===void 0||g.value===null)return;if($.theme&&g.property[0]==="-"&&g.property[1]==="-"){if(g.value==="initial"){g.value=void 0;return}$.keyframes||s.get(w).add(g)}if(g.value.includes("var("))if($.theme&&g.property[0]==="-"&&g.property[1]==="-")for(let y of xo(g.value))p.get(y).add(g.property);else t.trackUsedVariables(g.value);if(g.property==="animation")for(let y of Kt(g.value))c.add(y);o&2&&g.value.includes("color-mix(")&&i.get(w).add(g),w.push(g)}else if(g.kind==="rule"){let y=[];for(let E of g.nodes)h(E,y,$,A+1);let x={},U=new Set;for(let E of y){if(E.kind!=="declaration")continue;let N=`${E.property}:${E.value}:${E.important}`;x[N]??(x[N]=[]),x[N].push(E)}for(let E in x)for(let N=0;N<x[E].length-1;++N)U.add(x[E][N]);if(U.size>0&&(y=y.filter(E=>!U.has(E))),y.length===0)return;g.selector==="&"?w.push(...y):w.push({...g,nodes:y})}else if(g.kind==="at-rule"&&g.name==="@property"&&A===0){if(r.has(g.params))return;if(o&1){let x=g.params,U=null,E=!1;for(let _ of g.nodes)_.kind==="declaration"&&(_.property==="initial-value"?U=_.value:_.property==="inherits"&&(E=_.value==="true"));let N=l(x,U??"initial");N.src=g.src,E?d.push(N):f.push(N)}r.add(g.params);let y={...g,nodes:[]};for(let x of g.nodes)h(x,y.nodes,$,A+1);w.push(y)}else if(g.kind==="at-rule"){g.name==="@keyframes"&&($={...$,keyframes:!0});let y={...g,nodes:[]};for(let x of g.nodes)h(x,y.nodes,$,A+1);g.name==="@keyframes"&&$.theme&&u.add(y),(y.nodes.length>0||y.name==="@layer"||y.name==="@charset"||y.name==="@custom-media"||y.name==="@namespace"||y.name==="@import")&&w.push(y)}else if(g.kind==="at-root")for(let y of g.nodes){let x=[];h(y,x,$,0);for(let U of x)n.push(U)}else if(g.kind==="context"){if(g.context.reference)return;for(let y of g.nodes)h(y,w,{...$,...g.context},A)}else g.kind==="comment"&&w.push(g)}let b=[];for(let g of e)h(g,b,{},0);e:for(let[g,w]of s)for(let $ of w){if($o($.property,t.theme,p)){if($.property.startsWith(t.theme.prefixKey("--animate-")))for(let y of Kt($.value))c.add(y);continue}let A=g.indexOf($);if(g.splice(A,1),g.length===0){let y=Kr(b,x=>x.kind==="rule"&&x.nodes===g);if(!y||y.length===0)continue e;y.unshift({kind:"at-root",nodes:b});do{let x=y.pop();if(!x)break;let U=y[y.length-1];if(!U||U.kind!=="at-root"&&U.kind!=="at-rule")break;let E=U.nodes.indexOf(x);if(E===-1)break;U.nodes.splice(E,1)}while(!0);continue e}}for(let g of u)if(!c.has(g.params)){let w=n.indexOf(g);n.splice(w,1)}if(b=b.concat(n),o&2)for(let[g,w]of i)for(let $ of w){let A=g.indexOf($);if(A===-1||$.value==null)continue;let y=Y($.value),x=!1;if(F(y,N=>{if(N.kind!=="function"||N.value!=="color-mix")return;let _=!1,O=!1;if(F(N.nodes,M=>{if(M.kind=="word"&&M.value.toLowerCase()==="currentcolor"){O=!0,x=!0;return}let D=M,P=null,ie=new Set;do{if(D.kind!=="function"||D.value!=="var")return;let le=D.nodes[0];if(!le||le.kind!=="word")return;let a=le.value;if(ie.has(a)){_=!0;return}if(ie.add(a),x=!0,P=t.theme.resolveValue(null,[le.value]),!P){_=!0;return}if(P.toLowerCase()==="currentcolor"){O=!0;return}P.startsWith("var(")?D=Y(P)[0]:D=null}while(D);return R.Replace({kind:"word",value:P})}),_||O){let M=N.nodes.findIndex(P=>P.kind==="separator"&&P.value.trim().includes(","));if(M===-1)return;let D=N.nodes.length>M?N.nodes[M+1]:null;return D?R.Replace(D):void 0}else if(x){let M=N.nodes[2];M.kind==="word"&&(M.value==="oklab"||M.value==="oklch"||M.value==="lab"||M.value==="lch")&&(M.value="srgb")}}),!x)continue;let U={...$,value:G(y)},E=J("@supports (color: color-mix(in lab, red, red))",[$]);E.src=$.src,g.splice(A,1,U,E)}if(o&1){let g=[];if(d.length>0){let w=J(":root, :host",d);w.src=d[0].src,g.push(w)}if(f.length>0){let w=J("*, ::before, ::after, ::backdrop",f);w.src=f[0].src,g.push(w)}if(g.length>0){let w=b.findIndex(y=>!(y.kind==="comment"||y.kind==="at-rule"&&(y.name==="@charset"||y.name==="@import"))),$=q("@layer","properties",[]);$.src=g[0].src,b.splice(w<0?b.length:w,0,$);let A=J("@layer properties",[q("@supports","((-webkit-hyphens: none) and (not (margin-trim: inline))) or ((-moz-orient: inline) and (not (color:rgb(from red r g b))))",g)]);A.src=g[0].src,A.nodes[0].src=g[0].src,b.push(A)}}return b}function pe(e,t){let o=0,n={file:null,code:""};function r(i,u=0){let c="",d="  ".repeat(u);if(i.kind==="declaration"){if(c+=`${d}${i.property}: ${i.value}${i.important?" !important":""};
`,t){o+=d.length;let f=o;o+=i.property.length,o+=2,o+=i.value?.length??0,i.important&&(o+=11);let p=o;o+=2,i.dst=[n,f,p]}}else if(i.kind==="rule"){if(c+=`${d}${i.selector} {
`,t){o+=d.length;let f=o;o+=i.selector.length,o+=1;let p=o;i.dst=[n,f,p],o+=2}for(let f of i.nodes)c+=r(f,u+1);c+=`${d}}
`,t&&(o+=d.length,o+=2)}else if(i.kind==="at-rule"){if(i.nodes.length===0){let f=`${d}${i.name} ${i.params};
`;if(t){o+=d.length;let p=o;o+=i.name.length,o+=1,o+=i.params.length;let h=o;o+=2,i.dst=[n,p,h]}return f}if(c+=`${d}${i.name}${i.params?` ${i.params} `:" "}{
`,t){o+=d.length;let f=o;o+=i.name.length,i.params&&(o+=1,o+=i.params.length),o+=1;let p=o;i.dst=[n,f,p],o+=2}for(let f of i.nodes)c+=r(f,u+1);c+=`${d}}
`,t&&(o+=d.length,o+=2)}else if(i.kind==="comment"){if(c+=`${d}/*${i.value}*/
`,t){o+=d.length;let f=o;o+=2+i.value.length+2;let p=o;i.dst=[n,f,p],o+=1}}else if(i.kind==="context"||i.kind==="at-root")return"";return c}let s="";for(let i of e)s+=r(i,0);return n.code=s,s}function Kr(e,t){let o=[];return F(e,(n,r)=>{if(t(n))return o=r.path(),o.push(n),R.Stop}),o}function $o(e,t,o,n=new Set){if(n.has(e)||(n.add(e),t.getOptions(e)&24))return!0;{let r=o.get(e)??[];for(let s of r)if($o(s,t,o,n))return!0}return!1}function Kt(e){return e.split(/[\s,]+/)}function je(e){if(e.indexOf("(")===-1)return Ne(e);let t=Y(e);return Pn(t),e=G(t),e=pt(e),e}function Ne(e,t=!1){let o="";for(let n=0;n<e.length;n++){let r=e[n];r==="\\"&&e[n+1]==="_"?(o+="_",n+=1):r==="_"&&!t?o+=" ":o+=r}return o}function Pn(e){for(let t of e)switch(t.kind){case"function":{if(t.value==="url"||t.value.endsWith("_url")){t.value=Ne(t.value);break}if(t.value==="var"||t.value.endsWith("_var")||t.value==="theme"||t.value.endsWith("_theme")){t.value=Ne(t.value);for(let o=0;o<t.nodes.length;o++){if(o==0&&t.nodes[o].kind==="word"){t.nodes[o].value=Ne(t.nodes[o].value,!0);continue}Pn([t.nodes[o]])}break}t.value=Ne(t.value),Pn(t.nodes);break}case"separator":case"word":{t.value=Ne(t.value);break}default:Ur(t)}}function Ur(e){throw new Error(`Unexpected value: ${e}`)}var Wn=new Uint8Array(256);function ye(e){let t=0,o=e.length;for(let n=0;n<o;n++){let r=e.charCodeAt(n);switch(r){case 92:n+=1;break;case 39:case 34:for(;++n<o;){let s=e.charCodeAt(n);if(s===92){n+=1;continue}if(s===r)break}break;case 40:Wn[t]=41,t++;break;case 91:Wn[t]=93,t++;break;case 123:break;case 93:case 125:case 41:if(t===0)return!1;t>0&&r===Wn[t-1]&&t--;break;case 59:if(t===0)return!1;break}}return!0}var Fr=58,Ut=45,Ft=97,Mt=122;function Mr(e){switch(e.kind){case"arbitrary":return{kind:e.kind,property:e.property,value:e.value,modifier:e.modifier?{kind:e.modifier.kind,value:e.modifier.value}:null,variants:e.variants.map(De),important:e.important,raw:e.raw};case"static":return{kind:e.kind,root:e.root,variants:e.variants.map(De),important:e.important,raw:e.raw};case"functional":return{kind:e.kind,root:e.root,value:e.value?e.value.kind==="arbitrary"?{kind:e.value.kind,dataType:e.value.dataType,value:e.value.value}:{kind:e.value.kind,value:e.value.value,fraction:e.value.fraction}:null,modifier:e.modifier?{kind:e.modifier.kind,value:e.modifier.value}:null,variants:e.variants.map(De),important:e.important,raw:e.raw};default:throw new Error("Unknown candidate kind")}}function De(e){switch(e.kind){case"arbitrary":return{kind:e.kind,selector:e.selector,relative:e.relative};case"static":return{kind:e.kind,root:e.root};case"functional":return{kind:e.kind,root:e.root,value:e.value?{kind:e.value.kind,value:e.value.value}:null,modifier:e.modifier?{kind:e.modifier.kind,value:e.modifier.value}:null};case"compound":return{kind:e.kind,root:e.root,variant:De(e.variant),modifier:e.modifier?{kind:e.modifier.kind,value:e.modifier.value}:null};default:throw new Error("Unknown variant kind")}}function*_r(e,t){let o=L(e,":");if(t.theme.prefix){if(o.length===1||o[0]!==t.theme.prefix)return null;o.shift()}let n=o.pop(),r=[];for(let p=o.length-1;p>=0;--p){let h=t.parseVariant(o[p]);if(h===null)return;r.push(h)}let s=!1;n[n.length-1]==="!"?(s=!0,n=n.slice(0,-1)):n[0]==="!"&&(s=!0,n=n.slice(1)),t.utilities.has(n,"static")&&!n.includes("[")&&(yield{kind:"static",root:n,variants:r,important:s,raw:e});let[i,u=null,c]=L(n,"/");if(c)return;let d=u===null?null:Bn(u);if(u!==null&&d===null)return;if(i[0]==="["){if(i[i.length-1]!=="]")return;let p=i.charCodeAt(1);if(p!==Ut&&!(p>=Ft&&p<=Mt))return;i=i.slice(1,-1);let h=i.indexOf(":");if(h===-1||h===0||h===i.length-1)return;let b=i.slice(0,h),g=je(i.slice(h+1));if(!ye(g))return;yield{kind:"arbitrary",property:b,value:g,modifier:d,variants:r,important:s,raw:e};return}let f;if(i[i.length-1]==="]"){let p=i.indexOf("-[");if(p===-1)return;let h=i.slice(0,p);if(!t.utilities.has(h,"functional"))return;let b=i.slice(p+1);f=[[h,b]]}else if(i[i.length-1]===")"){let p=i.indexOf("-(");if(p===-1)return;let h=i.slice(0,p);if(!t.utilities.has(h,"functional"))return;let b=i.slice(p+2,-1),g=L(b,":"),w=null;if(g.length===2&&(w=g[0],b=g[1]),b[0]!=="-"||b[1]!=="-"||!ye(b))return;f=[[h,w===null?`[var(${b})]`:`[${w}:var(${b})]`]]}else f=zo(i,p=>t.utilities.has(p,"functional"));for(let[p,h]of f){let b={kind:"functional",root:p,modifier:d,value:null,variants:r,important:s,raw:e};if(h===null){yield b;continue}{let g=h.indexOf("[");if(g!==-1){if(h[h.length-1]!=="]")return;let w=je(h.slice(g+1,-1));if(!ye(w))continue;let $=null;for(let A=0;A<w.length;A++){let y=w.charCodeAt(A);if(y===Fr){$=w.slice(0,A),w=w.slice(A+1);break}if(!(y===Ut||y>=Ft&&y<=Mt))break}if(w.length===0||w.trim().length===0||$==="")continue;b.value={kind:"arbitrary",dataType:$||null,value:w}}else{let w=u===null||b.modifier?.kind==="arbitrary"?null:`${h}/${u}`;b.value={kind:"named",value:h,fraction:w}}}yield b}}function Bn(e){if(e[0]==="["&&e[e.length-1]==="]"){let t=je(e.slice(1,-1));return!ye(t)||t.length===0||t.trim().length===0?null:{kind:"arbitrary",value:t}}return e[0]==="("&&e[e.length-1]===")"?(e=e.slice(1,-1),e[0]!=="-"||e[1]!=="-"||!ye(e)?null:(e=`var(${e})`,{kind:"arbitrary",value:je(e)})):{kind:"named",value:e}}function Wr(e,t){if(e[0]==="["&&e[e.length-1]==="]"){if(e[1]==="@"&&e.includes("&"))return null;let o=je(e.slice(1,-1));if(!ye(o)||o.length===0||o.trim().length===0)return null;let n=o[0]===">"||o[0]==="+"||o[0]==="~";return!n&&o[0]!=="@"&&!o.includes("&")&&(o=`&:is(${o})`),{kind:"arbitrary",selector:o,relative:n}}{let[o,n=null,r]=L(e,"/");if(r)return null;let s=zo(o,i=>t.variants.has(i));for(let[i,u]of s)switch(t.variants.kind(i)){case"static":return u!==null||n!==null?null:{kind:"static",root:i};case"functional":{let c=n===null?null:Bn(n);if(n!==null&&c===null)return null;if(u===null)return{kind:"functional",root:i,modifier:c,value:null};if(u[u.length-1]==="]"){if(u[0]!=="[")continue;let d=je(u.slice(1,-1));return!ye(d)||d.length===0||d.trim().length===0?null:{kind:"functional",root:i,modifier:c,value:{kind:"arbitrary",value:d}}}if(u[u.length-1]===")"){if(u[0]!=="(")continue;let d=je(u.slice(1,-1));return!ye(d)||d.length===0||d.trim().length===0||d[0]!=="-"||d[1]!=="-"?null:{kind:"functional",root:i,modifier:c,value:{kind:"arbitrary",value:`var(${d})`}}}return{kind:"functional",root:i,modifier:c,value:{kind:"named",value:u}}}case"compound":{if(u===null)return null;n&&(i==="not"||i==="has"||i==="in")&&(u=`${u}/${n}`,n=null);let c=t.parseVariant(u);if(c===null||!t.variants.compoundsWith(i,c))return null;let d=n===null?null:Bn(n);return n!==null&&d===null?null:{kind:"compound",root:i,modifier:d,variant:c}}}}return null}function*zo(e,t){t(e)&&(yield[e,null]);let o=e.lastIndexOf("-");for(;o>0;){let n=e.slice(0,o);if(t(n)){let r=[n,e.slice(o+1)];if(r[1]===""||r[0]==="@"&&t("@")&&e[o]==="-")break;yield r}o=e.lastIndexOf("-",o-1)}e[0]==="@"&&t("@")&&(yield["@",e.slice(1)])}function Lr(e,t){let o=[];for(let r of t.variants)o.unshift(Qn(r));e.theme.prefix&&o.unshift(e.theme.prefix);let n="";if(t.kind==="static"&&(n+=t.root),t.kind==="functional"&&(n+=t.root,t.value))if(t.value.kind==="arbitrary"){if(t.value!==null){let r=et(t.value.value),s=r?t.value.value.slice(4,-1):t.value.value,[i,u]=r?["(",")"]:["[","]"];t.value.dataType?n+=`-${i}${t.value.dataType}:${Ee(s)}${u}`:n+=`-${i}${Ee(s)}${u}`}}else t.value.kind==="named"&&(n+=`-${t.value.value}`);return t.kind==="arbitrary"&&(n+=`[${t.property}:${Ee(t.value)}]`),(t.kind==="arbitrary"||t.kind==="functional")&&(n+=xn(t.modifier)),t.important&&(n+="!"),o.push(n),o.join(":")}function xn(e){if(e===null)return"";let t=et(e.value),o=t?e.value.slice(4,-1):e.value,[n,r]=t?["(",")"]:["[","]"];return e.kind==="arbitrary"?`/${n}${Ee(o)}${r}`:e.kind==="named"?`/${e.value}`:""}function Qn(e){if(e.kind==="static")return e.root;if(e.kind==="arbitrary")return`[${Ee(Pr(e.selector))}]`;let t="";if(e.kind==="functional"){t+=e.root;let o=e.root!=="@";if(e.value)if(e.value.kind==="arbitrary"){let n=et(e.value.value),r=n?e.value.value.slice(4,-1):e.value.value,[s,i]=n?["(",")"]:["[","]"];t+=`${o?"-":""}${s}${Ee(r)}${i}`}else e.value.kind==="named"&&(t+=`${o?"-":""}${e.value.value}`)}return e.kind==="compound"&&(t+=e.root,t+="-",t+=Qn(e.variant)),(e.kind==="functional"||e.kind==="compound")&&(t+=xn(e.modifier)),t}var Dr=new W(e=>{let t=Y(e),o=new Set;return F(t,(n,r)=>{let s=r.parent===null?t:r.parent.nodes??[];if(n.kind==="word"&&(n.value==="+"||n.value==="-"||n.value==="*"||n.value==="/")){let i=s.indexOf(n)??-1;if(i===-1)return;let u=s[i-1];if(u?.kind!=="separator"||u.value!==" ")return;let c=s[i+1];if(c?.kind!=="separator"||c.value!==" ")return;o.add(u),o.add(c)}else n.kind==="separator"&&n.value.length>0&&n.value.trim()===""?(s[0]===n||s[s.length-1]===n)&&o.add(n):n.kind==="separator"&&n.value.trim()===","&&(n.value=",")}),o.size>0&&F(t,n=>{if(o.has(n))return o.delete(n),R.ReplaceSkip([])}),qn(t),G(t)});function Ee(e){return Dr.get(e)}var Ir=new W(e=>{let t=Y(e);return t.length===3&&t[0].kind==="word"&&t[0].value==="&"&&t[1].kind==="separator"&&t[1].value===":"&&t[2].kind==="function"&&t[2].value==="is"?G(t[2].nodes):e});function Pr(e){return Ir.get(e)}function qn(e){for(let t of e)switch(t.kind){case"function":{if(t.value==="url"||t.value.endsWith("_url")){t.value=Fe(t.value);break}if(t.value==="var"||t.value.endsWith("_var")||t.value==="theme"||t.value.endsWith("_theme")){t.value=Fe(t.value);for(let o=0;o<t.nodes.length;o++)qn([t.nodes[o]]);break}t.value=Fe(t.value),qn(t.nodes);break}case"separator":t.value=Fe(t.value);break;case"word":{(t.value[0]!=="-"||t.value[1]!=="-")&&(t.value=Fe(t.value));break}default:qr(t)}}var Br=new W(e=>{let t=Y(e);return t.length===1&&t[0].kind==="function"&&t[0].value==="var"});function et(e){return Br.get(e)}function qr(e){throw new Error(`Unexpected value: ${e}`)}function Fe(e){return e.replaceAll("_",String.raw`\_`).replaceAll(" ","_")}function yn(e,t,o){if(e===t)return 0;let n=e.indexOf("("),r=t.indexOf("("),s=n===-1?e.replace(/[\d.]+/g,""):e.slice(0,n),i=r===-1?t.replace(/[\d.]+/g,""):t.slice(0,r),u=(s===i?0:s<i?-1:1)||(o==="asc"?parseInt(e)-parseInt(t):parseInt(t)-parseInt(e));return Number.isNaN(u)?e<t?-1:1:u}var Hr=new Set(["inset","inherit","initial","revert","unset"]),_t=/^-?(\d+|\.\d+)(.*?)$/g;function $n(e,t){return L(e,",").map(o=>{o=o.trim();let n=L(o," ").filter(c=>c.trim()!==""),r=null,s=null,i=null;for(let c of n)Hr.has(c)||(_t.test(c)?(s===null?s=c:i===null&&(i=c),_t.lastIndex=0):r===null&&(r=c));if(s===null||i===null)return o;let u=t(r??"currentcolor");return r!==null?o.replace(r,u):`${o} ${u}`}).join(", ")}var Yr=/^-?[a-z][a-zA-Z0-9/%._-]*$/,Gr=/^-?[a-z][a-zA-Z0-9/%._-]*-\*$/,zn=["0","0.5","1","1.5","2","2.5","3","3.5","4","5","6","7","8","9","10","11","12","14","16","20","24","28","32","36","40","44","48","52","56","60","64","72","80","96"],Xr=class{constructor(){fe(this,"utilities",new W(()=>[]));fe(this,"completions",new Map)}static(e,t){this.utilities.get(e).push({kind:"static",compileFn:t})}functional(e,t,o){this.utilities.get(e).push({kind:"functional",compileFn:t,options:o})}has(e,t){return this.utilities.has(e)&&this.utilities.get(e).some(o=>o.kind===t)}get(e){return this.utilities.has(e)?this.utilities.get(e):[]}getCompletions(e){return this.has(e,"static")?this.completions.get(e)?.()??[{supportsNegative:!1,values:[],modifiers:[]}]:this.completions.get(e)?.()??[]}suggest(e,t){let o=this.completions.get(e);o?this.completions.set(e,()=>[...o?.(),...t?.()]):this.completions.set(e,t)}keys(e){let t=[];for(let[o,n]of this.utilities.entries())for(let r of n)if(r.kind===e){t.push(o);break}return t}};function S(e,t,o){return q("@property",e,[l("syntax",o?`"${o}"`:'"*"'),l("inherits","false"),...t?[l("initial-value",t)]:[]])}function ee(e,t){if(t===null)return e;let o=Number(t);return Number.isNaN(o)||(t=`${o*100}%`),t==="100%"?e:`color-mix(in oklab, ${e} ${t}, transparent)`}function So(e,t){let o=Number(t);return Number.isNaN(o)||(t=`${o*100}%`),`oklab(from ${e} l a b / ${t})`}function Z(e,t,o){if(!t)return e;if(t.kind==="arbitrary")return ee(e,t.value);let n=o.resolve(t.value,["--opacity"]);return n?ee(e,n):nn(t.value)?ee(e,`${t.value}%`):null}function Q(e,t,o){let n=null;switch(e.value.value){case"inherit":{n="inherit";break}case"transparent":{n="transparent";break}case"current":{n="currentcolor";break}default:{n=t.resolve(e.value.value,o);break}}return n?Z(n,e.modifier,t):null}var Ao=/(\d+)_(\d+)/g;function Zr(e){let t=new Xr;function o(a,m){function*k(v){for(let C of e.keysInNamespaces(v))yield C.replace(Ao,(K,j,V)=>`${j}.${V}`)}let z=["1/2","1/3","2/3","1/4","2/4","3/4","1/5","2/5","3/5","4/5","1/6","2/6","3/6","4/6","5/6","1/12","2/12","3/12","4/12","5/12","6/12","7/12","8/12","9/12","10/12","11/12"];t.suggest(a,()=>{let v=[];for(let C of m()){if(typeof C=="string"){v.push({values:[C],modifiers:[]});continue}let K=[...C.values??[],...k(C.valueThemeKeys??[])],j=[...C.modifiers??[],...k(C.modifierThemeKeys??[])];C.supportsFractions&&K.push(...z),C.hasDefaultValue&&K.unshift(null),v.push({supportsNegative:C.supportsNegative,values:K,modifiers:j})}return v})}function n(a,m){t.static(a,()=>m.map(k=>typeof k=="function"?k():l(k[0],k[1])))}function r(a,m){function k({negative:z}){return v=>{let C=null,K=null;if(v.value)if(v.value.kind==="arbitrary"){if(v.modifier)return;C=v.value.value,K=v.value.dataType}else{if(C=e.resolve(v.value.fraction??v.value.value,m.themeKeys??[]),C===null&&m.supportsFractions&&v.value.fraction){let[j,V]=L(v.value.fraction,"/");if(!T(j)||!T(V))return;C=`calc(${v.value.fraction} * 100%)`}if(C===null&&z&&m.handleNegativeBareValue){if(C=m.handleNegativeBareValue(v.value),!C?.includes("/")&&v.modifier)return;if(C!==null)return m.handle(C,null)}if(C===null&&m.handleBareValue&&(C=m.handleBareValue(v.value),!C?.includes("/")&&v.modifier))return;if(C===null&&!z&&m.staticValues&&!v.modifier){let j=m.staticValues[v.value.value];if(j)return j.map(oe)}}else{if(v.modifier)return;C=m.defaultValue!==void 0?m.defaultValue:e.resolve(null,m.themeKeys??[])}if(C!==null)return m.handle(z?`calc(${C} * -1)`:C,K)}}if(m.supportsNegative&&t.functional(`-${a}`,k({negative:!0})),t.functional(a,k({negative:!1})),o(a,()=>[{supportsNegative:m.supportsNegative,valueThemeKeys:m.themeKeys??[],hasDefaultValue:m.defaultValue!==void 0&&m.defaultValue!==null,supportsFractions:m.supportsFractions}]),m.staticValues&&Object.keys(m.staticValues).length>0){let z=Object.keys(m.staticValues);o(a,()=>[{values:z}])}}function s(a,m){t.functional(a,k=>{if(!k.value)return;let z=null;if(k.value.kind==="arbitrary"?(z=k.value.value,z=Z(z,k.modifier,e)):z=Q(k,e,m.themeKeys),z!==null)return m.handle(z)}),o(a,()=>[{values:["current","inherit","transparent"],valueThemeKeys:m.themeKeys,modifiers:Array.from({length:21},(k,z)=>`${z*5}`)}])}function i(a,m,k,{supportsNegative:z=!1,supportsFractions:v=!1,staticValues:C}={}){z&&t.static(`-${a}-px`,()=>k("-1px")),t.static(`${a}-px`,()=>k("1px")),r(a,{themeKeys:m,supportsFractions:v,supportsNegative:z,defaultValue:null,handleBareValue:({value:K})=>{let j=e.resolve(null,["--spacing"]);return!j||!ue(K)?null:`calc(${j} * ${K})`},handleNegativeBareValue:({value:K})=>{let j=e.resolve(null,["--spacing"]);return!j||!ue(K)?null:`calc(${j} * -${K})`},handle:k,staticValues:C}),o(a,()=>[{values:e.get(["--spacing"])?zn:[],supportsNegative:z,supportsFractions:v,valueThemeKeys:m}])}n("sr-only",[["position","absolute"],["width","1px"],["height","1px"],["padding","0"],["margin","-1px"],["overflow","hidden"],["clip-path","inset(50%)"],["white-space","nowrap"],["border-width","0"]]),n("not-sr-only",[["position","static"],["width","auto"],["height","auto"],["padding","0"],["margin","0"],["overflow","visible"],["clip-path","none"],["white-space","normal"]]),n("pointer-events-none",[["pointer-events","none"]]),n("pointer-events-auto",[["pointer-events","auto"]]),n("visible",[["visibility","visible"]]),n("invisible",[["visibility","hidden"]]),n("collapse",[["visibility","collapse"]]),n("static",[["position","static"]]),n("fixed",[["position","fixed"]]),n("absolute",[["position","absolute"]]),n("relative",[["position","relative"]]),n("sticky",[["position","sticky"]]);for(let[a,m]of[["inset","inset"],["inset-x","inset-inline"],["inset-y","inset-block"],["start","inset-inline-start"],["end","inset-inline-end"],["top","top"],["right","right"],["bottom","bottom"],["left","left"]])n(`${a}-auto`,[[m,"auto"]]),n(`${a}-full`,[[m,"100%"]]),n(`-${a}-full`,[[m,"-100%"]]),i(a,["--inset","--spacing"],k=>[l(m,k)],{supportsNegative:!0,supportsFractions:!0});n("isolate",[["isolation","isolate"]]),n("isolation-auto",[["isolation","auto"]]),r("z",{supportsNegative:!0,handleBareValue:({value:a})=>T(a)?a:null,themeKeys:["--z-index"],handle:a=>[l("z-index",a)],staticValues:{auto:[l("z-index","auto")]}}),o("z",()=>[{supportsNegative:!0,values:["0","10","20","30","40","50"],valueThemeKeys:["--z-index"]}]),r("order",{supportsNegative:!0,handleBareValue:({value:a})=>T(a)?a:null,themeKeys:["--order"],handle:a=>[l("order",a)],staticValues:{first:[l("order","-9999")],last:[l("order","9999")]}}),o("order",()=>[{supportsNegative:!0,values:Array.from({length:12},(a,m)=>`${m+1}`),valueThemeKeys:["--order"]}]),r("col",{supportsNegative:!0,handleBareValue:({value:a})=>T(a)?a:null,themeKeys:["--grid-column"],handle:a=>[l("grid-column",a)],staticValues:{auto:[l("grid-column","auto")]}}),r("col-span",{handleBareValue:({value:a})=>T(a)?a:null,handle:a=>[l("grid-column",`span ${a} / span ${a}`)],staticValues:{full:[l("grid-column","1 / -1")]}}),r("col-start",{supportsNegative:!0,handleBareValue:({value:a})=>T(a)?a:null,themeKeys:["--grid-column-start"],handle:a=>[l("grid-column-start",a)],staticValues:{auto:[l("grid-column-start","auto")]}}),r("col-end",{supportsNegative:!0,handleBareValue:({value:a})=>T(a)?a:null,themeKeys:["--grid-column-end"],handle:a=>[l("grid-column-end",a)],staticValues:{auto:[l("grid-column-end","auto")]}}),o("col-span",()=>[{values:Array.from({length:12},(a,m)=>`${m+1}`),valueThemeKeys:[]}]),o("col-start",()=>[{supportsNegative:!0,values:Array.from({length:13},(a,m)=>`${m+1}`),valueThemeKeys:["--grid-column-start"]}]),o("col-end",()=>[{supportsNegative:!0,values:Array.from({length:13},(a,m)=>`${m+1}`),valueThemeKeys:["--grid-column-end"]}]),r("row",{supportsNegative:!0,handleBareValue:({value:a})=>T(a)?a:null,themeKeys:["--grid-row"],handle:a=>[l("grid-row",a)],staticValues:{auto:[l("grid-row","auto")]}}),r("row-span",{themeKeys:[],handleBareValue:({value:a})=>T(a)?a:null,handle:a=>[l("grid-row",`span ${a} / span ${a}`)],staticValues:{full:[l("grid-row","1 / -1")]}}),r("row-start",{supportsNegative:!0,handleBareValue:({value:a})=>T(a)?a:null,themeKeys:["--grid-row-start"],handle:a=>[l("grid-row-start",a)],staticValues:{auto:[l("grid-row-start","auto")]}}),r("row-end",{supportsNegative:!0,handleBareValue:({value:a})=>T(a)?a:null,themeKeys:["--grid-row-end"],handle:a=>[l("grid-row-end",a)],staticValues:{auto:[l("grid-row-end","auto")]}}),o("row-span",()=>[{values:Array.from({length:12},(a,m)=>`${m+1}`),valueThemeKeys:[]}]),o("row-start",()=>[{supportsNegative:!0,values:Array.from({length:13},(a,m)=>`${m+1}`),valueThemeKeys:["--grid-row-start"]}]),o("row-end",()=>[{supportsNegative:!0,values:Array.from({length:13},(a,m)=>`${m+1}`),valueThemeKeys:["--grid-row-end"]}]),n("float-start",[["float","inline-start"]]),n("float-end",[["float","inline-end"]]),n("float-right",[["float","right"]]),n("float-left",[["float","left"]]),n("float-none",[["float","none"]]),n("clear-start",[["clear","inline-start"]]),n("clear-end",[["clear","inline-end"]]),n("clear-right",[["clear","right"]]),n("clear-left",[["clear","left"]]),n("clear-both",[["clear","both"]]),n("clear-none",[["clear","none"]]);for(let[a,m]of[["m","margin"],["mx","margin-inline"],["my","margin-block"],["ms","margin-inline-start"],["me","margin-inline-end"],["mt","margin-top"],["mr","margin-right"],["mb","margin-bottom"],["ml","margin-left"]])n(`${a}-auto`,[[m,"auto"]]),i(a,["--margin","--spacing"],k=>[l(m,k)],{supportsNegative:!0});n("box-border",[["box-sizing","border-box"]]),n("box-content",[["box-sizing","content-box"]]),r("line-clamp",{themeKeys:["--line-clamp"],handleBareValue:({value:a})=>T(a)?a:null,handle:a=>[l("overflow","hidden"),l("display","-webkit-box"),l("-webkit-box-orient","vertical"),l("-webkit-line-clamp",a)],staticValues:{none:[l("overflow","visible"),l("display","block"),l("-webkit-box-orient","horizontal"),l("-webkit-line-clamp","unset")]}}),o("line-clamp",()=>[{values:["1","2","3","4","5","6"],valueThemeKeys:["--line-clamp"]}]),n("block",[["display","block"]]),n("inline-block",[["display","inline-block"]]),n("inline",[["display","inline"]]),n("hidden",[["display","none"]]),n("inline-flex",[["display","inline-flex"]]),n("table",[["display","table"]]),n("inline-table",[["display","inline-table"]]),n("table-caption",[["display","table-caption"]]),n("table-cell",[["display","table-cell"]]),n("table-column",[["display","table-column"]]),n("table-column-group",[["display","table-column-group"]]),n("table-footer-group",[["display","table-footer-group"]]),n("table-header-group",[["display","table-header-group"]]),n("table-row-group",[["display","table-row-group"]]),n("table-row",[["display","table-row"]]),n("flow-root",[["display","flow-root"]]),n("flex",[["display","flex"]]),n("grid",[["display","grid"]]),n("inline-grid",[["display","inline-grid"]]),n("contents",[["display","contents"]]),n("list-item",[["display","list-item"]]),n("field-sizing-content",[["field-sizing","content"]]),n("field-sizing-fixed",[["field-sizing","fixed"]]),r("aspect",{themeKeys:["--aspect"],handleBareValue:({fraction:a})=>{if(a===null)return null;let[m,k]=L(a,"/");return!T(m)||!T(k)?null:a},handle:a=>[l("aspect-ratio",a)],staticValues:{auto:[l("aspect-ratio","auto")],square:[l("aspect-ratio","1 / 1")]}});for(let[a,m]of[["full","100%"],["svw","100svw"],["lvw","100lvw"],["dvw","100dvw"],["svh","100svh"],["lvh","100lvh"],["dvh","100dvh"],["min","min-content"],["max","max-content"],["fit","fit-content"]])n(`size-${a}`,[["--tw-sort","size"],["width",m],["height",m]]),n(`w-${a}`,[["width",m]]),n(`h-${a}`,[["height",m]]),n(`min-w-${a}`,[["min-width",m]]),n(`min-h-${a}`,[["min-height",m]]),n(`max-w-${a}`,[["max-width",m]]),n(`max-h-${a}`,[["max-height",m]]);n("size-auto",[["--tw-sort","size"],["width","auto"],["height","auto"]]),n("w-auto",[["width","auto"]]),n("h-auto",[["height","auto"]]),n("min-w-auto",[["min-width","auto"]]),n("min-h-auto",[["min-height","auto"]]),n("h-lh",[["height","1lh"]]),n("min-h-lh",[["min-height","1lh"]]),n("max-h-lh",[["max-height","1lh"]]),n("w-screen",[["width","100vw"]]),n("min-w-screen",[["min-width","100vw"]]),n("max-w-screen",[["max-width","100vw"]]),n("h-screen",[["height","100vh"]]),n("min-h-screen",[["min-height","100vh"]]),n("max-h-screen",[["max-height","100vh"]]),n("max-w-none",[["max-width","none"]]),n("max-h-none",[["max-height","none"]]),i("size",["--size","--spacing"],a=>[l("--tw-sort","size"),l("width",a),l("height",a)],{supportsFractions:!0});for(let[a,m,k]of[["w",["--width","--spacing","--container"],"width"],["min-w",["--min-width","--spacing","--container"],"min-width"],["max-w",["--max-width","--spacing","--container"],"max-width"],["h",["--height","--spacing"],"height"],["min-h",["--min-height","--height","--spacing"],"min-height"],["max-h",["--max-height","--height","--spacing"],"max-height"]])i(a,m,z=>[l(k,z)],{supportsFractions:!0});t.static("container",()=>{let a=[...e.namespace("--breakpoint").values()];a.sort((k,z)=>yn(k,z,"asc"));let m=[l("--tw-sort","--tw-container-component"),l("width","100%")];for(let k of a)m.push(q("@media",`(width >= ${k})`,[l("max-width",k)]));return m}),n("flex-auto",[["flex","auto"]]),n("flex-initial",[["flex","0 auto"]]),n("flex-none",[["flex","none"]]),t.functional("flex",a=>{if(a.value){if(a.value.kind==="arbitrary")return a.modifier?void 0:[l("flex",a.value.value)];if(a.value.fraction){let[m,k]=L(a.value.fraction,"/");return!T(m)||!T(k)?void 0:[l("flex",`calc(${a.value.fraction} * 100%)`)]}if(T(a.value.value))return a.modifier?void 0:[l("flex",a.value.value)]}}),o("flex",()=>[{supportsFractions:!0},{values:Array.from({length:12},(a,m)=>`${m+1}`)}]),r("shrink",{defaultValue:"1",handleBareValue:({value:a})=>T(a)?a:null,handle:a=>[l("flex-shrink",a)]}),r("grow",{defaultValue:"1",handleBareValue:({value:a})=>T(a)?a:null,handle:a=>[l("flex-grow",a)]}),o("shrink",()=>[{values:["0"],valueThemeKeys:[],hasDefaultValue:!0}]),o("grow",()=>[{values:["0"],valueThemeKeys:[],hasDefaultValue:!0}]),n("basis-auto",[["flex-basis","auto"]]),n("basis-full",[["flex-basis","100%"]]),i("basis",["--flex-basis","--spacing","--container"],a=>[l("flex-basis",a)],{supportsFractions:!0}),n("table-auto",[["table-layout","auto"]]),n("table-fixed",[["table-layout","fixed"]]),n("caption-top",[["caption-side","top"]]),n("caption-bottom",[["caption-side","bottom"]]),n("border-collapse",[["border-collapse","collapse"]]),n("border-separate",[["border-collapse","separate"]]);let u=()=>B([S("--tw-border-spacing-x","0","<length>"),S("--tw-border-spacing-y","0","<length>")]);i("border-spacing",["--border-spacing","--spacing"],a=>[u(),l("--tw-border-spacing-x",a),l("--tw-border-spacing-y",a),l("border-spacing","var(--tw-border-spacing-x) var(--tw-border-spacing-y)")]),i("border-spacing-x",["--border-spacing","--spacing"],a=>[u(),l("--tw-border-spacing-x",a),l("border-spacing","var(--tw-border-spacing-x) var(--tw-border-spacing-y)")]),i("border-spacing-y",["--border-spacing","--spacing"],a=>[u(),l("--tw-border-spacing-y",a),l("border-spacing","var(--tw-border-spacing-x) var(--tw-border-spacing-y)")]),r("origin",{themeKeys:["--transform-origin"],handle:a=>[l("transform-origin",a)],staticValues:{center:[l("transform-origin","center")],top:[l("transform-origin","top")],"top-right":[l("transform-origin","100% 0")],right:[l("transform-origin","100%")],"bottom-right":[l("transform-origin","100% 100%")],bottom:[l("transform-origin","bottom")],"bottom-left":[l("transform-origin","0 100%")],left:[l("transform-origin","0")],"top-left":[l("transform-origin","0 0")]}}),r("perspective-origin",{themeKeys:["--perspective-origin"],handle:a=>[l("perspective-origin",a)],staticValues:{center:[l("perspective-origin","center")],top:[l("perspective-origin","top")],"top-right":[l("perspective-origin","100% 0")],right:[l("perspective-origin","100%")],"bottom-right":[l("perspective-origin","100% 100%")],bottom:[l("perspective-origin","bottom")],"bottom-left":[l("perspective-origin","0 100%")],left:[l("perspective-origin","0")],"top-left":[l("perspective-origin","0 0")]}}),r("perspective",{themeKeys:["--perspective"],handle:a=>[l("perspective",a)],staticValues:{none:[l("perspective","none")]}});let c=()=>B([S("--tw-translate-x","0"),S("--tw-translate-y","0"),S("--tw-translate-z","0")]);n("translate-none",[["translate","none"]]),n("-translate-full",[c,["--tw-translate-x","-100%"],["--tw-translate-y","-100%"],["translate","var(--tw-translate-x) var(--tw-translate-y)"]]),n("translate-full",[c,["--tw-translate-x","100%"],["--tw-translate-y","100%"],["translate","var(--tw-translate-x) var(--tw-translate-y)"]]),i("translate",["--translate","--spacing"],a=>[c(),l("--tw-translate-x",a),l("--tw-translate-y",a),l("translate","var(--tw-translate-x) var(--tw-translate-y)")],{supportsNegative:!0,supportsFractions:!0});for(let a of["x","y"])n(`-translate-${a}-full`,[c,[`--tw-translate-${a}`,"-100%"],["translate","var(--tw-translate-x) var(--tw-translate-y)"]]),n(`translate-${a}-full`,[c,[`--tw-translate-${a}`,"100%"],["translate","var(--tw-translate-x) var(--tw-translate-y)"]]),i(`translate-${a}`,["--translate","--spacing"],m=>[c(),l(`--tw-translate-${a}`,m),l("translate","var(--tw-translate-x) var(--tw-translate-y)")],{supportsNegative:!0,supportsFractions:!0});i("translate-z",["--translate","--spacing"],a=>[c(),l("--tw-translate-z",a),l("translate","var(--tw-translate-x) var(--tw-translate-y) var(--tw-translate-z)")],{supportsNegative:!0}),n("translate-3d",[c,["translate","var(--tw-translate-x) var(--tw-translate-y) var(--tw-translate-z)"]]);let d=()=>B([S("--tw-scale-x","1"),S("--tw-scale-y","1"),S("--tw-scale-z","1")]);n("scale-none",[["scale","none"]]);function f({negative:a}){return m=>{if(!m.value||m.modifier)return;let k;return m.value.kind==="arbitrary"?(k=m.value.value,k=a?`calc(${k} * -1)`:k,[l("scale",k)]):(k=e.resolve(m.value.value,["--scale"]),!k&&T(m.value.value)&&(k=`${m.value.value}%`),k?(k=a?`calc(${k} * -1)`:k,[d(),l("--tw-scale-x",k),l("--tw-scale-y",k),l("--tw-scale-z",k),l("scale","var(--tw-scale-x) var(--tw-scale-y)")]):void 0)}}t.functional("-scale",f({negative:!0})),t.functional("scale",f({negative:!1})),o("scale",()=>[{supportsNegative:!0,values:["0","50","75","90","95","100","105","110","125","150","200"],valueThemeKeys:["--scale"]}]);for(let a of["x","y","z"])r(`scale-${a}`,{supportsNegative:!0,themeKeys:["--scale"],handleBareValue:({value:m})=>T(m)?`${m}%`:null,handle:m=>[d(),l(`--tw-scale-${a}`,m),l("scale",`var(--tw-scale-x) var(--tw-scale-y)${a==="z"?" var(--tw-scale-z)":""}`)]}),o(`scale-${a}`,()=>[{supportsNegative:!0,values:["0","50","75","90","95","100","105","110","125","150","200"],valueThemeKeys:["--scale"]}]);n("scale-3d",[d,["scale","var(--tw-scale-x) var(--tw-scale-y) var(--tw-scale-z)"]]),n("rotate-none",[["rotate","none"]]);function p({negative:a}){return m=>{if(!m.value||m.modifier)return;let k;if(m.value.kind==="arbitrary"){k=m.value.value;let z=m.value.dataType??X(k,["angle","vector"]);if(z==="vector")return[l("rotate",`${k} var(--tw-rotate)`)];if(z!=="angle")return[l("rotate",a?`calc(${k} * -1)`:k)]}else if(k=e.resolve(m.value.value,["--rotate"]),!k&&T(m.value.value)&&(k=`${m.value.value}deg`),!k)return;return[l("rotate",a?`calc(${k} * -1)`:k)]}}t.functional("-rotate",p({negative:!0})),t.functional("rotate",p({negative:!1})),o("rotate",()=>[{supportsNegative:!0,values:["0","1","2","3","6","12","45","90","180"],valueThemeKeys:["--rotate"]}]);{let a=["var(--tw-rotate-x,)","var(--tw-rotate-y,)","var(--tw-rotate-z,)","var(--tw-skew-x,)","var(--tw-skew-y,)"].join(" "),m=()=>B([S("--tw-rotate-x"),S("--tw-rotate-y"),S("--tw-rotate-z"),S("--tw-skew-x"),S("--tw-skew-y")]);for(let k of["x","y","z"])r(`rotate-${k}`,{supportsNegative:!0,themeKeys:["--rotate"],handleBareValue:({value:z})=>T(z)?`${z}deg`:null,handle:z=>[m(),l(`--tw-rotate-${k}`,`rotate${k.toUpperCase()}(${z})`),l("transform",a)]}),o(`rotate-${k}`,()=>[{supportsNegative:!0,values:["0","1","2","3","6","12","45","90","180"],valueThemeKeys:["--rotate"]}]);r("skew",{supportsNegative:!0,themeKeys:["--skew"],handleBareValue:({value:k})=>T(k)?`${k}deg`:null,handle:k=>[m(),l("--tw-skew-x",`skewX(${k})`),l("--tw-skew-y",`skewY(${k})`),l("transform",a)]}),r("skew-x",{supportsNegative:!0,themeKeys:["--skew"],handleBareValue:({value:k})=>T(k)?`${k}deg`:null,handle:k=>[m(),l("--tw-skew-x",`skewX(${k})`),l("transform",a)]}),r("skew-y",{supportsNegative:!0,themeKeys:["--skew"],handleBareValue:({value:k})=>T(k)?`${k}deg`:null,handle:k=>[m(),l("--tw-skew-y",`skewY(${k})`),l("transform",a)]}),o("skew",()=>[{supportsNegative:!0,values:["0","1","2","3","6","12"],valueThemeKeys:["--skew"]}]),o("skew-x",()=>[{supportsNegative:!0,values:["0","1","2","3","6","12"],valueThemeKeys:["--skew"]}]),o("skew-y",()=>[{supportsNegative:!0,values:["0","1","2","3","6","12"],valueThemeKeys:["--skew"]}]),t.functional("transform",k=>{if(k.modifier)return;let z=null;if(k.value?k.value.kind==="arbitrary"&&(z=k.value.value):z=a,z!==null)return[m(),l("transform",z)]}),o("transform",()=>[{hasDefaultValue:!0}]),n("transform-cpu",[["transform",a]]),n("transform-gpu",[["transform",`translateZ(0) ${a}`]]),n("transform-none",[["transform","none"]])}n("transform-flat",[["transform-style","flat"]]),n("transform-3d",[["transform-style","preserve-3d"]]),n("transform-content",[["transform-box","content-box"]]),n("transform-border",[["transform-box","border-box"]]),n("transform-fill",[["transform-box","fill-box"]]),n("transform-stroke",[["transform-box","stroke-box"]]),n("transform-view",[["transform-box","view-box"]]),n("backface-visible",[["backface-visibility","visible"]]),n("backface-hidden",[["backface-visibility","hidden"]]);for(let a of["auto","default","pointer","wait","text","move","help","not-allowed","none","context-menu","progress","cell","crosshair","vertical-text","alias","copy","no-drop","grab","grabbing","all-scroll","col-resize","row-resize","n-resize","e-resize","s-resize","w-resize","ne-resize","nw-resize","se-resize","sw-resize","ew-resize","ns-resize","nesw-resize","nwse-resize","zoom-in","zoom-out"])n(`cursor-${a}`,[["cursor",a]]);r("cursor",{themeKeys:["--cursor"],handle:a=>[l("cursor",a)]});for(let a of["auto","none","manipulation"])n(`touch-${a}`,[["touch-action",a]]);let h=()=>B([S("--tw-pan-x"),S("--tw-pan-y"),S("--tw-pinch-zoom")]);for(let a of["x","left","right"])n(`touch-pan-${a}`,[h,["--tw-pan-x",`pan-${a}`],["touch-action","var(--tw-pan-x,) var(--tw-pan-y,) var(--tw-pinch-zoom,)"]]);for(let a of["y","up","down"])n(`touch-pan-${a}`,[h,["--tw-pan-y",`pan-${a}`],["touch-action","var(--tw-pan-x,) var(--tw-pan-y,) var(--tw-pinch-zoom,)"]]);n("touch-pinch-zoom",[h,["--tw-pinch-zoom","pinch-zoom"],["touch-action","var(--tw-pan-x,) var(--tw-pan-y,) var(--tw-pinch-zoom,)"]]);for(let a of["none","text","all","auto"])n(`select-${a}`,[["-webkit-user-select",a],["user-select",a]]);n("resize-none",[["resize","none"]]),n("resize-x",[["resize","horizontal"]]),n("resize-y",[["resize","vertical"]]),n("resize",[["resize","both"]]),n("snap-none",[["scroll-snap-type","none"]]);let b=()=>B([S("--tw-scroll-snap-strictness","proximity","*")]);for(let a of["x","y","both"])n(`snap-${a}`,[b,["scroll-snap-type",`${a} var(--tw-scroll-snap-strictness)`]]);n("snap-mandatory",[b,["--tw-scroll-snap-strictness","mandatory"]]),n("snap-proximity",[b,["--tw-scroll-snap-strictness","proximity"]]),n("snap-align-none",[["scroll-snap-align","none"]]),n("snap-start",[["scroll-snap-align","start"]]),n("snap-end",[["scroll-snap-align","end"]]),n("snap-center",[["scroll-snap-align","center"]]),n("snap-normal",[["scroll-snap-stop","normal"]]),n("snap-always",[["scroll-snap-stop","always"]]);for(let[a,m]of[["scroll-m","scroll-margin"],["scroll-mx","scroll-margin-inline"],["scroll-my","scroll-margin-block"],["scroll-ms","scroll-margin-inline-start"],["scroll-me","scroll-margin-inline-end"],["scroll-mt","scroll-margin-top"],["scroll-mr","scroll-margin-right"],["scroll-mb","scroll-margin-bottom"],["scroll-ml","scroll-margin-left"]])i(a,["--scroll-margin","--spacing"],k=>[l(m,k)],{supportsNegative:!0});for(let[a,m]of[["scroll-p","scroll-padding"],["scroll-px","scroll-padding-inline"],["scroll-py","scroll-padding-block"],["scroll-ps","scroll-padding-inline-start"],["scroll-pe","scroll-padding-inline-end"],["scroll-pt","scroll-padding-top"],["scroll-pr","scroll-padding-right"],["scroll-pb","scroll-padding-bottom"],["scroll-pl","scroll-padding-left"]])i(a,["--scroll-padding","--spacing"],k=>[l(m,k)]);n("list-inside",[["list-style-position","inside"]]),n("list-outside",[["list-style-position","outside"]]),r("list",{themeKeys:["--list-style-type"],handle:a=>[l("list-style-type",a)],staticValues:{none:[l("list-style-type","none")],disc:[l("list-style-type","disc")],decimal:[l("list-style-type","decimal")]}}),r("list-image",{themeKeys:["--list-style-image"],handle:a=>[l("list-style-image",a)],staticValues:{none:[l("list-style-image","none")]}}),n("appearance-none",[["appearance","none"]]),n("appearance-auto",[["appearance","auto"]]),n("scheme-normal",[["color-scheme","normal"]]),n("scheme-dark",[["color-scheme","dark"]]),n("scheme-light",[["color-scheme","light"]]),n("scheme-light-dark",[["color-scheme","light dark"]]),n("scheme-only-dark",[["color-scheme","only dark"]]),n("scheme-only-light",[["color-scheme","only light"]]),r("columns",{themeKeys:["--columns","--container"],handleBareValue:({value:a})=>T(a)?a:null,handle:a=>[l("columns",a)],staticValues:{auto:[l("columns","auto")]}}),o("columns",()=>[{values:Array.from({length:12},(a,m)=>`${m+1}`),valueThemeKeys:["--columns","--container"]}]);for(let a of["auto","avoid","all","avoid-page","page","left","right","column"])n(`break-before-${a}`,[["break-before",a]]);for(let a of["auto","avoid","avoid-page","avoid-column"])n(`break-inside-${a}`,[["break-inside",a]]);for(let a of["auto","avoid","all","avoid-page","page","left","right","column"])n(`break-after-${a}`,[["break-after",a]]);n("grid-flow-row",[["grid-auto-flow","row"]]),n("grid-flow-col",[["grid-auto-flow","column"]]),n("grid-flow-dense",[["grid-auto-flow","dense"]]),n("grid-flow-row-dense",[["grid-auto-flow","row dense"]]),n("grid-flow-col-dense",[["grid-auto-flow","column dense"]]),r("auto-cols",{themeKeys:["--grid-auto-columns"],handle:a=>[l("grid-auto-columns",a)],staticValues:{auto:[l("grid-auto-columns","auto")],min:[l("grid-auto-columns","min-content")],max:[l("grid-auto-columns","max-content")],fr:[l("grid-auto-columns","minmax(0, 1fr)")]}}),r("auto-rows",{themeKeys:["--grid-auto-rows"],handle:a=>[l("grid-auto-rows",a)],staticValues:{auto:[l("grid-auto-rows","auto")],min:[l("grid-auto-rows","min-content")],max:[l("grid-auto-rows","max-content")],fr:[l("grid-auto-rows","minmax(0, 1fr)")]}}),r("grid-cols",{themeKeys:["--grid-template-columns"],handleBareValue:({value:a})=>Un(a)?`repeat(${a}, minmax(0, 1fr))`:null,handle:a=>[l("grid-template-columns",a)],staticValues:{none:[l("grid-template-columns","none")],subgrid:[l("grid-template-columns","subgrid")]}}),r("grid-rows",{themeKeys:["--grid-template-rows"],handleBareValue:({value:a})=>Un(a)?`repeat(${a}, minmax(0, 1fr))`:null,handle:a=>[l("grid-template-rows",a)],staticValues:{none:[l("grid-template-rows","none")],subgrid:[l("grid-template-rows","subgrid")]}}),o("grid-cols",()=>[{values:Array.from({length:12},(a,m)=>`${m+1}`),valueThemeKeys:["--grid-template-columns"]}]),o("grid-rows",()=>[{values:Array.from({length:12},(a,m)=>`${m+1}`),valueThemeKeys:["--grid-template-rows"]}]),n("flex-row",[["flex-direction","row"]]),n("flex-row-reverse",[["flex-direction","row-reverse"]]),n("flex-col",[["flex-direction","column"]]),n("flex-col-reverse",[["flex-direction","column-reverse"]]),n("flex-wrap",[["flex-wrap","wrap"]]),n("flex-nowrap",[["flex-wrap","nowrap"]]),n("flex-wrap-reverse",[["flex-wrap","wrap-reverse"]]),n("place-content-center",[["place-content","center"]]),n("place-content-start",[["place-content","start"]]),n("place-content-end",[["place-content","end"]]),n("place-content-center-safe",[["place-content","safe center"]]),n("place-content-end-safe",[["place-content","safe end"]]),n("place-content-between",[["place-content","space-between"]]),n("place-content-around",[["place-content","space-around"]]),n("place-content-evenly",[["place-content","space-evenly"]]),n("place-content-baseline",[["place-content","baseline"]]),n("place-content-stretch",[["place-content","stretch"]]),n("place-items-center",[["place-items","center"]]),n("place-items-start",[["place-items","start"]]),n("place-items-end",[["place-items","end"]]),n("place-items-center-safe",[["place-items","safe center"]]),n("place-items-end-safe",[["place-items","safe end"]]),n("place-items-baseline",[["place-items","baseline"]]),n("place-items-stretch",[["place-items","stretch"]]),n("content-normal",[["align-content","normal"]]),n("content-center",[["align-content","center"]]),n("content-start",[["align-content","flex-start"]]),n("content-end",[["align-content","flex-end"]]),n("content-center-safe",[["align-content","safe center"]]),n("content-end-safe",[["align-content","safe flex-end"]]),n("content-between",[["align-content","space-between"]]),n("content-around",[["align-content","space-around"]]),n("content-evenly",[["align-content","space-evenly"]]),n("content-baseline",[["align-content","baseline"]]),n("content-stretch",[["align-content","stretch"]]),n("items-center",[["align-items","center"]]),n("items-start",[["align-items","flex-start"]]),n("items-end",[["align-items","flex-end"]]),n("items-center-safe",[["align-items","safe center"]]),n("items-end-safe",[["align-items","safe flex-end"]]),n("items-baseline",[["align-items","baseline"]]),n("items-baseline-last",[["align-items","last baseline"]]),n("items-stretch",[["align-items","stretch"]]),n("justify-normal",[["justify-content","normal"]]),n("justify-center",[["justify-content","center"]]),n("justify-start",[["justify-content","flex-start"]]),n("justify-end",[["justify-content","flex-end"]]),n("justify-center-safe",[["justify-content","safe center"]]),n("justify-end-safe",[["justify-content","safe flex-end"]]),n("justify-between",[["justify-content","space-between"]]),n("justify-around",[["justify-content","space-around"]]),n("justify-evenly",[["justify-content","space-evenly"]]),n("justify-baseline",[["justify-content","baseline"]]),n("justify-stretch",[["justify-content","stretch"]]),n("justify-items-normal",[["justify-items","normal"]]),n("justify-items-center",[["justify-items","center"]]),n("justify-items-start",[["justify-items","start"]]),n("justify-items-end",[["justify-items","end"]]),n("justify-items-center-safe",[["justify-items","safe center"]]),n("justify-items-end-safe",[["justify-items","safe end"]]),n("justify-items-stretch",[["justify-items","stretch"]]),i("gap",["--gap","--spacing"],a=>[l("gap",a)]),i("gap-x",["--gap","--spacing"],a=>[l("column-gap",a)]),i("gap-y",["--gap","--spacing"],a=>[l("row-gap",a)]),i("space-x",["--space","--spacing"],a=>[B([S("--tw-space-x-reverse","0")]),H(":where(& > :not(:last-child))",[l("--tw-sort","row-gap"),l("--tw-space-x-reverse","0"),l("margin-inline-start",`calc(${a} * var(--tw-space-x-reverse))`),l("margin-inline-end",`calc(${a} * calc(1 - var(--tw-space-x-reverse)))`)])],{supportsNegative:!0}),i("space-y",["--space","--spacing"],a=>[B([S("--tw-space-y-reverse","0")]),H(":where(& > :not(:last-child))",[l("--tw-sort","column-gap"),l("--tw-space-y-reverse","0"),l("margin-block-start",`calc(${a} * var(--tw-space-y-reverse))`),l("margin-block-end",`calc(${a} * calc(1 - var(--tw-space-y-reverse)))`)])],{supportsNegative:!0}),n("space-x-reverse",[()=>B([S("--tw-space-x-reverse","0")]),()=>H(":where(& > :not(:last-child))",[l("--tw-sort","row-gap"),l("--tw-space-x-reverse","1")])]),n("space-y-reverse",[()=>B([S("--tw-space-y-reverse","0")]),()=>H(":where(& > :not(:last-child))",[l("--tw-sort","column-gap"),l("--tw-space-y-reverse","1")])]),n("accent-auto",[["accent-color","auto"]]),s("accent",{themeKeys:["--accent-color","--color"],handle:a=>[l("accent-color",a)]}),s("caret",{themeKeys:["--caret-color","--color"],handle:a=>[l("caret-color",a)]}),s("divide",{themeKeys:["--divide-color","--border-color","--color"],handle:a=>[H(":where(& > :not(:last-child))",[l("--tw-sort","divide-color"),l("border-color",a)])]}),n("place-self-auto",[["place-self","auto"]]),n("place-self-start",[["place-self","start"]]),n("place-self-end",[["place-self","end"]]),n("place-self-center",[["place-self","center"]]),n("place-self-end-safe",[["place-self","safe end"]]),n("place-self-center-safe",[["place-self","safe center"]]),n("place-self-stretch",[["place-self","stretch"]]),n("self-auto",[["align-self","auto"]]),n("self-start",[["align-self","flex-start"]]),n("self-end",[["align-self","flex-end"]]),n("self-center",[["align-self","center"]]),n("self-end-safe",[["align-self","safe flex-end"]]),n("self-center-safe",[["align-self","safe center"]]),n("self-stretch",[["align-self","stretch"]]),n("self-baseline",[["align-self","baseline"]]),n("self-baseline-last",[["align-self","last baseline"]]),n("justify-self-auto",[["justify-self","auto"]]),n("justify-self-start",[["justify-self","flex-start"]]),n("justify-self-end",[["justify-self","flex-end"]]),n("justify-self-center",[["justify-self","center"]]),n("justify-self-end-safe",[["justify-self","safe flex-end"]]),n("justify-self-center-safe",[["justify-self","safe center"]]),n("justify-self-stretch",[["justify-self","stretch"]]);for(let a of["auto","hidden","clip","visible","scroll"])n(`overflow-${a}`,[["overflow",a]]),n(`overflow-x-${a}`,[["overflow-x",a]]),n(`overflow-y-${a}`,[["overflow-y",a]]);for(let a of["auto","contain","none"])n(`overscroll-${a}`,[["overscroll-behavior",a]]),n(`overscroll-x-${a}`,[["overscroll-behavior-x",a]]),n(`overscroll-y-${a}`,[["overscroll-behavior-y",a]]);n("scroll-auto",[["scroll-behavior","auto"]]),n("scroll-smooth",[["scroll-behavior","smooth"]]),n("truncate",[["overflow","hidden"],["text-overflow","ellipsis"],["white-space","nowrap"]]),n("text-ellipsis",[["text-overflow","ellipsis"]]),n("text-clip",[["text-overflow","clip"]]),n("hyphens-none",[["-webkit-hyphens","none"],["hyphens","none"]]),n("hyphens-manual",[["-webkit-hyphens","manual"],["hyphens","manual"]]),n("hyphens-auto",[["-webkit-hyphens","auto"],["hyphens","auto"]]),n("whitespace-normal",[["white-space","normal"]]),n("whitespace-nowrap",[["white-space","nowrap"]]),n("whitespace-pre",[["white-space","pre"]]),n("whitespace-pre-line",[["white-space","pre-line"]]),n("whitespace-pre-wrap",[["white-space","pre-wrap"]]),n("whitespace-break-spaces",[["white-space","break-spaces"]]),n("text-wrap",[["text-wrap","wrap"]]),n("text-nowrap",[["text-wrap","nowrap"]]),n("text-balance",[["text-wrap","balance"]]),n("text-pretty",[["text-wrap","pretty"]]),n("break-normal",[["overflow-wrap","normal"],["word-break","normal"]]),n("break-all",[["word-break","break-all"]]),n("break-keep",[["word-break","keep-all"]]),n("wrap-anywhere",[["overflow-wrap","anywhere"]]),n("wrap-break-word",[["overflow-wrap","break-word"]]),n("wrap-normal",[["overflow-wrap","normal"]]);for(let[a,m]of[["rounded",["border-radius"]],["rounded-s",["border-start-start-radius","border-end-start-radius"]],["rounded-e",["border-start-end-radius","border-end-end-radius"]],["rounded-t",["border-top-left-radius","border-top-right-radius"]],["rounded-r",["border-top-right-radius","border-bottom-right-radius"]],["rounded-b",["border-bottom-right-radius","border-bottom-left-radius"]],["rounded-l",["border-top-left-radius","border-bottom-left-radius"]],["rounded-ss",["border-start-start-radius"]],["rounded-se",["border-start-end-radius"]],["rounded-ee",["border-end-end-radius"]],["rounded-es",["border-end-start-radius"]],["rounded-tl",["border-top-left-radius"]],["rounded-tr",["border-top-right-radius"]],["rounded-br",["border-bottom-right-radius"]],["rounded-bl",["border-bottom-left-radius"]]])r(a,{themeKeys:["--radius"],handle:k=>m.map(z=>l(z,k)),staticValues:{none:m.map(k=>l(k,"0")),full:m.map(k=>l(k,"calc(infinity * 1px)"))}});n("border-solid",[["--tw-border-style","solid"],["border-style","solid"]]),n("border-dashed",[["--tw-border-style","dashed"],["border-style","dashed"]]),n("border-dotted",[["--tw-border-style","dotted"],["border-style","dotted"]]),n("border-double",[["--tw-border-style","double"],["border-style","double"]]),n("border-hidden",[["--tw-border-style","hidden"],["border-style","hidden"]]),n("border-none",[["--tw-border-style","none"],["border-style","none"]]);{let a=function(k,z){t.functional(k,v=>{if(!v.value){if(v.modifier)return;let C=e.get(["--default-border-width"])??"1px",K=z.width(C);return K?[m(),...K]:void 0}if(v.value.kind==="arbitrary"){let C=v.value.value;switch(v.value.dataType??X(C,["color","line-width","length"])){case"line-width":case"length":{if(v.modifier)return;let K=z.width(C);return K?[m(),...K]:void 0}default:return C=Z(C,v.modifier,e),C===null?void 0:z.color(C)}}{let C=Q(v,e,["--border-color","--color"]);if(C)return z.color(C)}{if(v.modifier)return;let C=e.resolve(v.value.value,["--border-width"]);if(C){let K=z.width(C);return K?[m(),...K]:void 0}if(T(v.value.value)){let K=z.width(`${v.value.value}px`);return K?[m(),...K]:void 0}}}),o(k,()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--border-color","--color"],modifiers:Array.from({length:21},(v,C)=>`${C*5}`),hasDefaultValue:!0},{values:["0","2","4","8"],valueThemeKeys:["--border-width"]}])};var g=a;let m=()=>B([S("--tw-border-style","solid")]);a("border",{width:k=>[l("border-style","var(--tw-border-style)"),l("border-width",k)],color:k=>[l("border-color",k)]}),a("border-x",{width:k=>[l("border-inline-style","var(--tw-border-style)"),l("border-inline-width",k)],color:k=>[l("border-inline-color",k)]}),a("border-y",{width:k=>[l("border-block-style","var(--tw-border-style)"),l("border-block-width",k)],color:k=>[l("border-block-color",k)]}),a("border-s",{width:k=>[l("border-inline-start-style","var(--tw-border-style)"),l("border-inline-start-width",k)],color:k=>[l("border-inline-start-color",k)]}),a("border-e",{width:k=>[l("border-inline-end-style","var(--tw-border-style)"),l("border-inline-end-width",k)],color:k=>[l("border-inline-end-color",k)]}),a("border-t",{width:k=>[l("border-top-style","var(--tw-border-style)"),l("border-top-width",k)],color:k=>[l("border-top-color",k)]}),a("border-r",{width:k=>[l("border-right-style","var(--tw-border-style)"),l("border-right-width",k)],color:k=>[l("border-right-color",k)]}),a("border-b",{width:k=>[l("border-bottom-style","var(--tw-border-style)"),l("border-bottom-width",k)],color:k=>[l("border-bottom-color",k)]}),a("border-l",{width:k=>[l("border-left-style","var(--tw-border-style)"),l("border-left-width",k)],color:k=>[l("border-left-color",k)]}),r("divide-x",{defaultValue:e.get(["--default-border-width"])??"1px",themeKeys:["--divide-width","--border-width"],handleBareValue:({value:k})=>T(k)?`${k}px`:null,handle:k=>[B([S("--tw-divide-x-reverse","0")]),H(":where(& > :not(:last-child))",[l("--tw-sort","divide-x-width"),m(),l("--tw-divide-x-reverse","0"),l("border-inline-style","var(--tw-border-style)"),l("border-inline-start-width",`calc(${k} * var(--tw-divide-x-reverse))`),l("border-inline-end-width",`calc(${k} * calc(1 - var(--tw-divide-x-reverse)))`)])]}),r("divide-y",{defaultValue:e.get(["--default-border-width"])??"1px",themeKeys:["--divide-width","--border-width"],handleBareValue:({value:k})=>T(k)?`${k}px`:null,handle:k=>[B([S("--tw-divide-y-reverse","0")]),H(":where(& > :not(:last-child))",[l("--tw-sort","divide-y-width"),m(),l("--tw-divide-y-reverse","0"),l("border-bottom-style","var(--tw-border-style)"),l("border-top-style","var(--tw-border-style)"),l("border-top-width",`calc(${k} * var(--tw-divide-y-reverse))`),l("border-bottom-width",`calc(${k} * calc(1 - var(--tw-divide-y-reverse)))`)])]}),o("divide-x",()=>[{values:["0","2","4","8"],valueThemeKeys:["--divide-width","--border-width"],hasDefaultValue:!0}]),o("divide-y",()=>[{values:["0","2","4","8"],valueThemeKeys:["--divide-width","--border-width"],hasDefaultValue:!0}]),n("divide-x-reverse",[()=>B([S("--tw-divide-x-reverse","0")]),()=>H(":where(& > :not(:last-child))",[l("--tw-divide-x-reverse","1")])]),n("divide-y-reverse",[()=>B([S("--tw-divide-y-reverse","0")]),()=>H(":where(& > :not(:last-child))",[l("--tw-divide-y-reverse","1")])]);for(let k of["solid","dashed","dotted","double","none"])n(`divide-${k}`,[()=>H(":where(& > :not(:last-child))",[l("--tw-sort","divide-style"),l("--tw-border-style",k),l("border-style",k)])])}n("bg-auto",[["background-size","auto"]]),n("bg-cover",[["background-size","cover"]]),n("bg-contain",[["background-size","contain"]]),r("bg-size",{handle(a){if(a)return[l("background-size",a)]}}),n("bg-fixed",[["background-attachment","fixed"]]),n("bg-local",[["background-attachment","local"]]),n("bg-scroll",[["background-attachment","scroll"]]),n("bg-top",[["background-position","top"]]),n("bg-top-left",[["background-position","left top"]]),n("bg-top-right",[["background-position","right top"]]),n("bg-bottom",[["background-position","bottom"]]),n("bg-bottom-left",[["background-position","left bottom"]]),n("bg-bottom-right",[["background-position","right bottom"]]),n("bg-left",[["background-position","left"]]),n("bg-right",[["background-position","right"]]),n("bg-center",[["background-position","center"]]),r("bg-position",{handle(a){if(a)return[l("background-position",a)]}}),n("bg-repeat",[["background-repeat","repeat"]]),n("bg-no-repeat",[["background-repeat","no-repeat"]]),n("bg-repeat-x",[["background-repeat","repeat-x"]]),n("bg-repeat-y",[["background-repeat","repeat-y"]]),n("bg-repeat-round",[["background-repeat","round"]]),n("bg-repeat-space",[["background-repeat","space"]]),n("bg-none",[["background-image","none"]]);{let a=function(C){let K="in oklab";if(C?.kind==="named")switch(C.value){case"longer":case"shorter":case"increasing":case"decreasing":K=`in oklch ${C.value} hue`;break;default:K=`in ${C.value}`}else C?.kind==="arbitrary"&&(K=C.value);return K},m=function({negative:C}){return K=>{if(!K.value)return;if(K.value.kind==="arbitrary"){if(K.modifier)return;let I=K.value.value;switch(K.value.dataType??X(I,["angle"])){case"angle":return I=C?`calc(${I} * -1)`:`${I}`,[l("--tw-gradient-position",I),l("background-image",`linear-gradient(var(--tw-gradient-stops,${I}))`)];default:return C?void 0:[l("--tw-gradient-position",I),l("background-image",`linear-gradient(var(--tw-gradient-stops,${I}))`)]}}let j=K.value.value;if(!C&&v.has(j))j=v.get(j);else if(T(j))j=C?`calc(${j}deg * -1)`:`${j}deg`;else return;let V=a(K.modifier);return[l("--tw-gradient-position",`${j}`),J("@supports (background-image: linear-gradient(in lab, red, red))",[l("--tw-gradient-position",`${j} ${V}`)]),l("background-image","linear-gradient(var(--tw-gradient-stops))")]}},k=function({negative:C}){return K=>{if(K.value?.kind==="arbitrary"){if(K.modifier)return;let I=K.value.value;return[l("--tw-gradient-position",I),l("background-image",`conic-gradient(var(--tw-gradient-stops,${I}))`)]}let j=a(K.modifier);if(!K.value)return[l("--tw-gradient-position",j),l("background-image","conic-gradient(var(--tw-gradient-stops))")];let V=K.value.value;if(T(V))return V=C?`calc(${V}deg * -1)`:`${V}deg`,[l("--tw-gradient-position",`from ${V} ${j}`),l("background-image","conic-gradient(var(--tw-gradient-stops))")]}};var w=a,$=m,A=k;let z=["oklab","oklch","srgb","hsl","longer","shorter","increasing","decreasing"],v=new Map([["to-t","to top"],["to-tr","to top right"],["to-r","to right"],["to-br","to bottom right"],["to-b","to bottom"],["to-bl","to bottom left"],["to-l","to left"],["to-tl","to top left"]]);t.functional("-bg-linear",m({negative:!0})),t.functional("bg-linear",m({negative:!1})),o("bg-linear",()=>[{values:[...v.keys()],modifiers:z},{values:["0","30","60","90","120","150","180","210","240","270","300","330"],supportsNegative:!0,modifiers:z}]),t.functional("-bg-conic",k({negative:!0})),t.functional("bg-conic",k({negative:!1})),o("bg-conic",()=>[{hasDefaultValue:!0,modifiers:z},{values:["0","30","60","90","120","150","180","210","240","270","300","330"],supportsNegative:!0,modifiers:z}]),t.functional("bg-radial",C=>{if(!C.value){let K=a(C.modifier);return[l("--tw-gradient-position",K),l("background-image","radial-gradient(var(--tw-gradient-stops))")]}if(C.value.kind==="arbitrary"){if(C.modifier)return;let K=C.value.value;return[l("--tw-gradient-position",K),l("background-image",`radial-gradient(var(--tw-gradient-stops,${K}))`)]}}),o("bg-radial",()=>[{hasDefaultValue:!0,modifiers:z}])}t.functional("bg",a=>{if(a.value){if(a.value.kind==="arbitrary"){let m=a.value.value;switch(a.value.dataType??X(m,["image","color","percentage","position","bg-size","length","url"])){case"percentage":case"position":return a.modifier?void 0:[l("background-position",m)];case"bg-size":case"length":case"size":return a.modifier?void 0:[l("background-size",m)];case"image":case"url":return a.modifier?void 0:[l("background-image",m)];default:return m=Z(m,a.modifier,e),m===null?void 0:[l("background-color",m)]}}{let m=Q(a,e,["--background-color","--color"]);if(m)return[l("background-color",m)]}{if(a.modifier)return;let m=e.resolve(a.value.value,["--background-image"]);if(m)return[l("background-image",m)]}}}),o("bg",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--background-color","--color"],modifiers:Array.from({length:21},(a,m)=>`${m*5}`)},{values:[],valueThemeKeys:["--background-image"]}]);let y=()=>B([S("--tw-gradient-position"),S("--tw-gradient-from","#0000","<color>"),S("--tw-gradient-via","#0000","<color>"),S("--tw-gradient-to","#0000","<color>"),S("--tw-gradient-stops"),S("--tw-gradient-via-stops"),S("--tw-gradient-from-position","0%","<length-percentage>"),S("--tw-gradient-via-position","50%","<length-percentage>"),S("--tw-gradient-to-position","100%","<length-percentage>")]);function x(a,m){t.functional(a,k=>{if(k.value){if(k.value.kind==="arbitrary"){let z=k.value.value;switch(k.value.dataType??X(z,["color","length","percentage"])){case"length":case"percentage":return k.modifier?void 0:m.position(z);default:return z=Z(z,k.modifier,e),z===null?void 0:m.color(z)}}{let z=Q(k,e,["--background-color","--color"]);if(z)return m.color(z)}{if(k.modifier)return;let z=e.resolve(k.value.value,["--gradient-color-stop-positions"]);if(z)return m.position(z);if(k.value.value[k.value.value.length-1]==="%"&&T(k.value.value.slice(0,-1)))return m.position(k.value.value)}}}),o(a,()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--background-color","--color"],modifiers:Array.from({length:21},(k,z)=>`${z*5}`)},{values:Array.from({length:21},(k,z)=>`${z*5}%`),valueThemeKeys:["--gradient-color-stop-positions"]}])}x("from",{color:a=>[y(),l("--tw-sort","--tw-gradient-from"),l("--tw-gradient-from",a),l("--tw-gradient-stops","var(--tw-gradient-via-stops, var(--tw-gradient-position), var(--tw-gradient-from) var(--tw-gradient-from-position), var(--tw-gradient-to) var(--tw-gradient-to-position))")],position:a=>[y(),l("--tw-gradient-from-position",a)]}),n("via-none",[["--tw-gradient-via-stops","initial"]]),x("via",{color:a=>[y(),l("--tw-sort","--tw-gradient-via"),l("--tw-gradient-via",a),l("--tw-gradient-via-stops","var(--tw-gradient-position), var(--tw-gradient-from) var(--tw-gradient-from-position), var(--tw-gradient-via) var(--tw-gradient-via-position), var(--tw-gradient-to) var(--tw-gradient-to-position)"),l("--tw-gradient-stops","var(--tw-gradient-via-stops)")],position:a=>[y(),l("--tw-gradient-via-position",a)]}),x("to",{color:a=>[y(),l("--tw-sort","--tw-gradient-to"),l("--tw-gradient-to",a),l("--tw-gradient-stops","var(--tw-gradient-via-stops, var(--tw-gradient-position), var(--tw-gradient-from) var(--tw-gradient-from-position), var(--tw-gradient-to) var(--tw-gradient-to-position))")],position:a=>[y(),l("--tw-gradient-to-position",a)]}),n("mask-none",[["mask-image","none"]]),t.functional("mask",a=>{if(!a.value||a.modifier||a.value.kind!=="arbitrary")return;let m=a.value.value;switch(a.value.dataType??X(m,["image","percentage","position","bg-size","length","url"])){case"percentage":case"position":return a.modifier?void 0:[l("mask-position",m)];case"bg-size":case"length":case"size":return[l("mask-size",m)];case"image":case"url":default:return[l("mask-image",m)]}}),n("mask-add",[["mask-composite","add"]]),n("mask-subtract",[["mask-composite","subtract"]]),n("mask-intersect",[["mask-composite","intersect"]]),n("mask-exclude",[["mask-composite","exclude"]]),n("mask-alpha",[["mask-mode","alpha"]]),n("mask-luminance",[["mask-mode","luminance"]]),n("mask-match",[["mask-mode","match-source"]]),n("mask-type-alpha",[["mask-type","alpha"]]),n("mask-type-luminance",[["mask-type","luminance"]]),n("mask-auto",[["mask-size","auto"]]),n("mask-cover",[["mask-size","cover"]]),n("mask-contain",[["mask-size","contain"]]),r("mask-size",{handle(a){if(a)return[l("mask-size",a)]}}),n("mask-top",[["mask-position","top"]]),n("mask-top-left",[["mask-position","left top"]]),n("mask-top-right",[["mask-position","right top"]]),n("mask-bottom",[["mask-position","bottom"]]),n("mask-bottom-left",[["mask-position","left bottom"]]),n("mask-bottom-right",[["mask-position","right bottom"]]),n("mask-left",[["mask-position","left"]]),n("mask-right",[["mask-position","right"]]),n("mask-center",[["mask-position","center"]]),r("mask-position",{handle(a){if(a)return[l("mask-position",a)]}}),n("mask-repeat",[["mask-repeat","repeat"]]),n("mask-no-repeat",[["mask-repeat","no-repeat"]]),n("mask-repeat-x",[["mask-repeat","repeat-x"]]),n("mask-repeat-y",[["mask-repeat","repeat-y"]]),n("mask-repeat-round",[["mask-repeat","round"]]),n("mask-repeat-space",[["mask-repeat","space"]]),n("mask-clip-border",[["mask-clip","border-box"]]),n("mask-clip-padding",[["mask-clip","padding-box"]]),n("mask-clip-content",[["mask-clip","content-box"]]),n("mask-clip-fill",[["mask-clip","fill-box"]]),n("mask-clip-stroke",[["mask-clip","stroke-box"]]),n("mask-clip-view",[["mask-clip","view-box"]]),n("mask-no-clip",[["mask-clip","no-clip"]]),n("mask-origin-border",[["mask-origin","border-box"]]),n("mask-origin-padding",[["mask-origin","padding-box"]]),n("mask-origin-content",[["mask-origin","content-box"]]),n("mask-origin-fill",[["mask-origin","fill-box"]]),n("mask-origin-stroke",[["mask-origin","stroke-box"]]),n("mask-origin-view",[["mask-origin","view-box"]]);let U=()=>B([S("--tw-mask-linear","linear-gradient(#fff, #fff)"),S("--tw-mask-radial","linear-gradient(#fff, #fff)"),S("--tw-mask-conic","linear-gradient(#fff, #fff)")]);function E(a,m){t.functional(a,k=>{if(k.value){if(k.value.kind==="arbitrary"){let z=k.value.value;switch(k.value.dataType??X(z,["length","percentage","color"])){case"color":return z=Z(z,k.modifier,e),z===null?void 0:m.color(z);case"percentage":return k.modifier||!T(z.slice(0,-1))?void 0:m.position(z);default:return k.modifier?void 0:m.position(z)}}{let z=Q(k,e,["--background-color","--color"]);if(z)return m.color(z)}{if(k.modifier)return;let z=X(k.value.value,["number","percentage"]);if(!z)return;switch(z){case"number":{let v=e.resolve(null,["--spacing"]);return!v||!ue(k.value.value)?void 0:m.position(`calc(${v} * ${k.value.value})`)}case"percentage":return T(k.value.value.slice(0,-1))?m.position(k.value.value):void 0;default:return}}}}),o(a,()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--background-color","--color"],modifiers:Array.from({length:21},(k,z)=>`${z*5}`)},{values:Array.from({length:21},(k,z)=>`${z*5}%`),valueThemeKeys:["--gradient-color-stop-positions"]}]),o(a,()=>[{values:Array.from({length:21},(k,z)=>`${z*5}%`)},{values:e.get(["--spacing"])?zn:[]},{values:["current","inherit","transparent"],valueThemeKeys:["--background-color","--color"],modifiers:Array.from({length:21},(k,z)=>`${z*5}`)}])}let N=()=>B([S("--tw-mask-left","linear-gradient(#fff, #fff)"),S("--tw-mask-right","linear-gradient(#fff, #fff)"),S("--tw-mask-bottom","linear-gradient(#fff, #fff)"),S("--tw-mask-top","linear-gradient(#fff, #fff)")]);function _(a,m,k){E(a,{color(z){let v=[U(),N(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-linear","var(--tw-mask-left), var(--tw-mask-right), var(--tw-mask-bottom), var(--tw-mask-top)")];for(let C of["top","right","bottom","left"])k[C]&&(v.push(l(`--tw-mask-${C}`,`linear-gradient(to ${C}, var(--tw-mask-${C}-from-color) var(--tw-mask-${C}-from-position), var(--tw-mask-${C}-to-color) var(--tw-mask-${C}-to-position))`)),v.push(B([S(`--tw-mask-${C}-from-position`,"0%"),S(`--tw-mask-${C}-to-position`,"100%"),S(`--tw-mask-${C}-from-color`,"black"),S(`--tw-mask-${C}-to-color`,"transparent")])),v.push(l(`--tw-mask-${C}-${m}-color`,z)));return v},position(z){let v=[U(),N(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-linear","var(--tw-mask-left), var(--tw-mask-right), var(--tw-mask-bottom), var(--tw-mask-top)")];for(let C of["top","right","bottom","left"])k[C]&&(v.push(l(`--tw-mask-${C}`,`linear-gradient(to ${C}, var(--tw-mask-${C}-from-color) var(--tw-mask-${C}-from-position), var(--tw-mask-${C}-to-color) var(--tw-mask-${C}-to-position))`)),v.push(B([S(`--tw-mask-${C}-from-position`,"0%"),S(`--tw-mask-${C}-to-position`,"100%"),S(`--tw-mask-${C}-from-color`,"black"),S(`--tw-mask-${C}-to-color`,"transparent")])),v.push(l(`--tw-mask-${C}-${m}-position`,z)));return v}})}_("mask-x-from","from",{top:!1,right:!0,bottom:!1,left:!0}),_("mask-x-to","to",{top:!1,right:!0,bottom:!1,left:!0}),_("mask-y-from","from",{top:!0,right:!1,bottom:!0,left:!1}),_("mask-y-to","to",{top:!0,right:!1,bottom:!0,left:!1}),_("mask-t-from","from",{top:!0,right:!1,bottom:!1,left:!1}),_("mask-t-to","to",{top:!0,right:!1,bottom:!1,left:!1}),_("mask-r-from","from",{top:!1,right:!0,bottom:!1,left:!1}),_("mask-r-to","to",{top:!1,right:!0,bottom:!1,left:!1}),_("mask-b-from","from",{top:!1,right:!1,bottom:!0,left:!1}),_("mask-b-to","to",{top:!1,right:!1,bottom:!0,left:!1}),_("mask-l-from","from",{top:!1,right:!1,bottom:!1,left:!0}),_("mask-l-to","to",{top:!1,right:!1,bottom:!1,left:!0});let O=()=>B([S("--tw-mask-linear-position","0deg"),S("--tw-mask-linear-from-position","0%"),S("--tw-mask-linear-to-position","100%"),S("--tw-mask-linear-from-color","black"),S("--tw-mask-linear-to-color","transparent")]);r("mask-linear",{defaultValue:null,supportsNegative:!0,supportsFractions:!1,handleBareValue(a){return T(a.value)?`calc(1deg * ${a.value})`:null},handleNegativeBareValue(a){return T(a.value)?`calc(1deg * -${a.value})`:null},handle:a=>[U(),O(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-linear","linear-gradient(var(--tw-mask-linear-stops, var(--tw-mask-linear-position)))"),l("--tw-mask-linear-position",a)]}),o("mask-linear",()=>[{supportsNegative:!0,values:["0","1","2","3","6","12","45","90","180"]}]),E("mask-linear-from",{color:a=>[U(),O(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-linear-stops","var(--tw-mask-linear-position), var(--tw-mask-linear-from-color) var(--tw-mask-linear-from-position), var(--tw-mask-linear-to-color) var(--tw-mask-linear-to-position)"),l("--tw-mask-linear","linear-gradient(var(--tw-mask-linear-stops))"),l("--tw-mask-linear-from-color",a)],position:a=>[U(),O(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-linear-stops","var(--tw-mask-linear-position), var(--tw-mask-linear-from-color) var(--tw-mask-linear-from-position), var(--tw-mask-linear-to-color) var(--tw-mask-linear-to-position)"),l("--tw-mask-linear","linear-gradient(var(--tw-mask-linear-stops))"),l("--tw-mask-linear-from-position",a)]}),E("mask-linear-to",{color:a=>[U(),O(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-linear-stops","var(--tw-mask-linear-position), var(--tw-mask-linear-from-color) var(--tw-mask-linear-from-position), var(--tw-mask-linear-to-color) var(--tw-mask-linear-to-position)"),l("--tw-mask-linear","linear-gradient(var(--tw-mask-linear-stops))"),l("--tw-mask-linear-to-color",a)],position:a=>[U(),O(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-linear-stops","var(--tw-mask-linear-position), var(--tw-mask-linear-from-color) var(--tw-mask-linear-from-position), var(--tw-mask-linear-to-color) var(--tw-mask-linear-to-position)"),l("--tw-mask-linear","linear-gradient(var(--tw-mask-linear-stops))"),l("--tw-mask-linear-to-position",a)]});let M=()=>B([S("--tw-mask-radial-from-position","0%"),S("--tw-mask-radial-to-position","100%"),S("--tw-mask-radial-from-color","black"),S("--tw-mask-radial-to-color","transparent"),S("--tw-mask-radial-shape","ellipse"),S("--tw-mask-radial-size","farthest-corner"),S("--tw-mask-radial-position","center")]);n("mask-circle",[["--tw-mask-radial-shape","circle"]]),n("mask-ellipse",[["--tw-mask-radial-shape","ellipse"]]),n("mask-radial-closest-side",[["--tw-mask-radial-size","closest-side"]]),n("mask-radial-farthest-side",[["--tw-mask-radial-size","farthest-side"]]),n("mask-radial-closest-corner",[["--tw-mask-radial-size","closest-corner"]]),n("mask-radial-farthest-corner",[["--tw-mask-radial-size","farthest-corner"]]),n("mask-radial-at-top",[["--tw-mask-radial-position","top"]]),n("mask-radial-at-top-left",[["--tw-mask-radial-position","top left"]]),n("mask-radial-at-top-right",[["--tw-mask-radial-position","top right"]]),n("mask-radial-at-bottom",[["--tw-mask-radial-position","bottom"]]),n("mask-radial-at-bottom-left",[["--tw-mask-radial-position","bottom left"]]),n("mask-radial-at-bottom-right",[["--tw-mask-radial-position","bottom right"]]),n("mask-radial-at-left",[["--tw-mask-radial-position","left"]]),n("mask-radial-at-right",[["--tw-mask-radial-position","right"]]),n("mask-radial-at-center",[["--tw-mask-radial-position","center"]]),r("mask-radial-at",{defaultValue:null,supportsNegative:!1,supportsFractions:!1,handle:a=>[l("--tw-mask-radial-position",a)]}),r("mask-radial",{defaultValue:null,supportsNegative:!1,supportsFractions:!1,handle:a=>[U(),M(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-radial","radial-gradient(var(--tw-mask-radial-stops, var(--tw-mask-radial-size)))"),l("--tw-mask-radial-size",a)]}),E("mask-radial-from",{color:a=>[U(),M(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-radial-stops","var(--tw-mask-radial-shape) var(--tw-mask-radial-size) at var(--tw-mask-radial-position), var(--tw-mask-radial-from-color) var(--tw-mask-radial-from-position), var(--tw-mask-radial-to-color) var(--tw-mask-radial-to-position)"),l("--tw-mask-radial","radial-gradient(var(--tw-mask-radial-stops))"),l("--tw-mask-radial-from-color",a)],position:a=>[U(),M(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-radial-stops","var(--tw-mask-radial-shape) var(--tw-mask-radial-size) at var(--tw-mask-radial-position), var(--tw-mask-radial-from-color) var(--tw-mask-radial-from-position), var(--tw-mask-radial-to-color) var(--tw-mask-radial-to-position)"),l("--tw-mask-radial","radial-gradient(var(--tw-mask-radial-stops))"),l("--tw-mask-radial-from-position",a)]}),E("mask-radial-to",{color:a=>[U(),M(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-radial-stops","var(--tw-mask-radial-shape) var(--tw-mask-radial-size) at var(--tw-mask-radial-position), var(--tw-mask-radial-from-color) var(--tw-mask-radial-from-position), var(--tw-mask-radial-to-color) var(--tw-mask-radial-to-position)"),l("--tw-mask-radial","radial-gradient(var(--tw-mask-radial-stops))"),l("--tw-mask-radial-to-color",a)],position:a=>[U(),M(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-radial-stops","var(--tw-mask-radial-shape) var(--tw-mask-radial-size) at var(--tw-mask-radial-position), var(--tw-mask-radial-from-color) var(--tw-mask-radial-from-position), var(--tw-mask-radial-to-color) var(--tw-mask-radial-to-position)"),l("--tw-mask-radial","radial-gradient(var(--tw-mask-radial-stops))"),l("--tw-mask-radial-to-position",a)]});let D=()=>B([S("--tw-mask-conic-position","0deg"),S("--tw-mask-conic-from-position","0%"),S("--tw-mask-conic-to-position","100%"),S("--tw-mask-conic-from-color","black"),S("--tw-mask-conic-to-color","transparent")]);r("mask-conic",{defaultValue:null,supportsNegative:!0,supportsFractions:!1,handleBareValue(a){return T(a.value)?`calc(1deg * ${a.value})`:null},handleNegativeBareValue(a){return T(a.value)?`calc(1deg * -${a.value})`:null},handle:a=>[U(),D(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-conic","conic-gradient(var(--tw-mask-conic-stops, var(--tw-mask-conic-position)))"),l("--tw-mask-conic-position",a)]}),o("mask-conic",()=>[{supportsNegative:!0,values:["0","1","2","3","6","12","45","90","180"]}]),E("mask-conic-from",{color:a=>[U(),D(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-conic-stops","from var(--tw-mask-conic-position), var(--tw-mask-conic-from-color) var(--tw-mask-conic-from-position), var(--tw-mask-conic-to-color) var(--tw-mask-conic-to-position)"),l("--tw-mask-conic","conic-gradient(var(--tw-mask-conic-stops))"),l("--tw-mask-conic-from-color",a)],position:a=>[U(),D(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-conic-stops","from var(--tw-mask-conic-position), var(--tw-mask-conic-from-color) var(--tw-mask-conic-from-position), var(--tw-mask-conic-to-color) var(--tw-mask-conic-to-position)"),l("--tw-mask-conic","conic-gradient(var(--tw-mask-conic-stops))"),l("--tw-mask-conic-from-position",a)]}),E("mask-conic-to",{color:a=>[U(),D(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-conic-stops","from var(--tw-mask-conic-position), var(--tw-mask-conic-from-color) var(--tw-mask-conic-from-position), var(--tw-mask-conic-to-color) var(--tw-mask-conic-to-position)"),l("--tw-mask-conic","conic-gradient(var(--tw-mask-conic-stops))"),l("--tw-mask-conic-to-color",a)],position:a=>[U(),D(),l("mask-image","var(--tw-mask-linear), var(--tw-mask-radial), var(--tw-mask-conic)"),l("mask-composite","intersect"),l("--tw-mask-conic-stops","from var(--tw-mask-conic-position), var(--tw-mask-conic-from-color) var(--tw-mask-conic-from-position), var(--tw-mask-conic-to-color) var(--tw-mask-conic-to-position)"),l("--tw-mask-conic","conic-gradient(var(--tw-mask-conic-stops))"),l("--tw-mask-conic-to-position",a)]}),n("box-decoration-slice",[["-webkit-box-decoration-break","slice"],["box-decoration-break","slice"]]),n("box-decoration-clone",[["-webkit-box-decoration-break","clone"],["box-decoration-break","clone"]]),n("bg-clip-text",[["background-clip","text"]]),n("bg-clip-border",[["background-clip","border-box"]]),n("bg-clip-padding",[["background-clip","padding-box"]]),n("bg-clip-content",[["background-clip","content-box"]]),n("bg-origin-border",[["background-origin","border-box"]]),n("bg-origin-padding",[["background-origin","padding-box"]]),n("bg-origin-content",[["background-origin","content-box"]]);for(let a of["normal","multiply","screen","overlay","darken","lighten","color-dodge","color-burn","hard-light","soft-light","difference","exclusion","hue","saturation","color","luminosity"])n(`bg-blend-${a}`,[["background-blend-mode",a]]),n(`mix-blend-${a}`,[["mix-blend-mode",a]]);n("mix-blend-plus-darker",[["mix-blend-mode","plus-darker"]]),n("mix-blend-plus-lighter",[["mix-blend-mode","plus-lighter"]]),n("fill-none",[["fill","none"]]),t.functional("fill",a=>{if(!a.value)return;if(a.value.kind==="arbitrary"){let k=Z(a.value.value,a.modifier,e);return k===null?void 0:[l("fill",k)]}let m=Q(a,e,["--fill","--color"]);if(m)return[l("fill",m)]}),o("fill",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--fill","--color"],modifiers:Array.from({length:21},(a,m)=>`${m*5}`)}]),n("stroke-none",[["stroke","none"]]),t.functional("stroke",a=>{if(a.value){if(a.value.kind==="arbitrary"){let m=a.value.value;switch(a.value.dataType??X(m,["color","number","length","percentage"])){case"number":case"length":case"percentage":return a.modifier?void 0:[l("stroke-width",m)];default:return m=Z(a.value.value,a.modifier,e),m===null?void 0:[l("stroke",m)]}}{let m=Q(a,e,["--stroke","--color"]);if(m)return[l("stroke",m)]}{let m=e.resolve(a.value.value,["--stroke-width"]);if(m)return[l("stroke-width",m)];if(T(a.value.value))return[l("stroke-width",a.value.value)]}}}),o("stroke",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--stroke","--color"],modifiers:Array.from({length:21},(a,m)=>`${m*5}`)},{values:["0","1","2","3"],valueThemeKeys:["--stroke-width"]}]),n("object-contain",[["object-fit","contain"]]),n("object-cover",[["object-fit","cover"]]),n("object-fill",[["object-fit","fill"]]),n("object-none",[["object-fit","none"]]),n("object-scale-down",[["object-fit","scale-down"]]),r("object",{themeKeys:["--object-position"],handle:a=>[l("object-position",a)],staticValues:{top:[l("object-position","top")],"top-left":[l("object-position","left top")],"top-right":[l("object-position","right top")],bottom:[l("object-position","bottom")],"bottom-left":[l("object-position","left bottom")],"bottom-right":[l("object-position","right bottom")],left:[l("object-position","left")],right:[l("object-position","right")],center:[l("object-position","center")]}});for(let[a,m]of[["p","padding"],["px","padding-inline"],["py","padding-block"],["ps","padding-inline-start"],["pe","padding-inline-end"],["pt","padding-top"],["pr","padding-right"],["pb","padding-bottom"],["pl","padding-left"]])i(a,["--padding","--spacing"],k=>[l(m,k)]);n("text-left",[["text-align","left"]]),n("text-center",[["text-align","center"]]),n("text-right",[["text-align","right"]]),n("text-justify",[["text-align","justify"]]),n("text-start",[["text-align","start"]]),n("text-end",[["text-align","end"]]),i("indent",["--text-indent","--spacing"],a=>[l("text-indent",a)],{supportsNegative:!0}),n("align-baseline",[["vertical-align","baseline"]]),n("align-top",[["vertical-align","top"]]),n("align-middle",[["vertical-align","middle"]]),n("align-bottom",[["vertical-align","bottom"]]),n("align-text-top",[["vertical-align","text-top"]]),n("align-text-bottom",[["vertical-align","text-bottom"]]),n("align-sub",[["vertical-align","sub"]]),n("align-super",[["vertical-align","super"]]),r("align",{themeKeys:[],handle:a=>[l("vertical-align",a)]}),t.functional("font",a=>{if(!(!a.value||a.modifier)){if(a.value.kind==="arbitrary"){let m=a.value.value;switch(a.value.dataType??X(m,["number","generic-name","family-name"])){case"generic-name":case"family-name":return[l("font-family",m)];default:return[B([S("--tw-font-weight")]),l("--tw-font-weight",m),l("font-weight",m)]}}{let m=e.resolveWith(a.value.value,["--font"],["--font-feature-settings","--font-variation-settings"]);if(m){let[k,z={}]=m;return[l("font-family",k),l("font-feature-settings",z["--font-feature-settings"]),l("font-variation-settings",z["--font-variation-settings"])]}}{let m=e.resolve(a.value.value,["--font-weight"]);if(m)return[B([S("--tw-font-weight")]),l("--tw-font-weight",m),l("font-weight",m)]}}}),o("font",()=>[{values:[],valueThemeKeys:["--font"]},{values:[],valueThemeKeys:["--font-weight"]}]),n("uppercase",[["text-transform","uppercase"]]),n("lowercase",[["text-transform","lowercase"]]),n("capitalize",[["text-transform","capitalize"]]),n("normal-case",[["text-transform","none"]]),n("italic",[["font-style","italic"]]),n("not-italic",[["font-style","normal"]]),n("underline",[["text-decoration-line","underline"]]),n("overline",[["text-decoration-line","overline"]]),n("line-through",[["text-decoration-line","line-through"]]),n("no-underline",[["text-decoration-line","none"]]),n("font-stretch-normal",[["font-stretch","normal"]]),n("font-stretch-ultra-condensed",[["font-stretch","ultra-condensed"]]),n("font-stretch-extra-condensed",[["font-stretch","extra-condensed"]]),n("font-stretch-condensed",[["font-stretch","condensed"]]),n("font-stretch-semi-condensed",[["font-stretch","semi-condensed"]]),n("font-stretch-semi-expanded",[["font-stretch","semi-expanded"]]),n("font-stretch-expanded",[["font-stretch","expanded"]]),n("font-stretch-extra-expanded",[["font-stretch","extra-expanded"]]),n("font-stretch-ultra-expanded",[["font-stretch","ultra-expanded"]]),r("font-stretch",{handleBareValue:({value:a})=>{if(!a.endsWith("%"))return null;let m=Number(a.slice(0,-1));return!T(m)||Number.isNaN(m)||m<50||m>200?null:a},handle:a=>[l("font-stretch",a)]}),o("font-stretch",()=>[{values:["50%","75%","90%","95%","100%","105%","110%","125%","150%","200%"]}]),s("placeholder",{themeKeys:["--background-color","--color"],handle:a=>[H("&::placeholder",[l("--tw-sort","placeholder-color"),l("color",a)])]}),n("decoration-solid",[["text-decoration-style","solid"]]),n("decoration-double",[["text-decoration-style","double"]]),n("decoration-dotted",[["text-decoration-style","dotted"]]),n("decoration-dashed",[["text-decoration-style","dashed"]]),n("decoration-wavy",[["text-decoration-style","wavy"]]),n("decoration-auto",[["text-decoration-thickness","auto"]]),n("decoration-from-font",[["text-decoration-thickness","from-font"]]),t.functional("decoration",a=>{if(a.value){if(a.value.kind==="arbitrary"){let m=a.value.value;switch(a.value.dataType??X(m,["color","length","percentage"])){case"length":case"percentage":return a.modifier?void 0:[l("text-decoration-thickness",m)];default:return m=Z(m,a.modifier,e),m===null?void 0:[l("text-decoration-color",m)]}}{let m=e.resolve(a.value.value,["--text-decoration-thickness"]);if(m)return a.modifier?void 0:[l("text-decoration-thickness",m)];if(T(a.value.value))return a.modifier?void 0:[l("text-decoration-thickness",`${a.value.value}px`)]}{let m=Q(a,e,["--text-decoration-color","--color"]);if(m)return[l("text-decoration-color",m)]}}}),o("decoration",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--text-decoration-color","--color"],modifiers:Array.from({length:21},(a,m)=>`${m*5}`)},{values:["0","1","2"],valueThemeKeys:["--text-decoration-thickness"]}]),r("animate",{themeKeys:["--animate"],handle:a=>[l("animation",a)],staticValues:{none:[l("animation","none")]}});{let a=["var(--tw-blur,)","var(--tw-brightness,)","var(--tw-contrast,)","var(--tw-grayscale,)","var(--tw-hue-rotate,)","var(--tw-invert,)","var(--tw-saturate,)","var(--tw-sepia,)","var(--tw-drop-shadow,)"].join(" "),m=["var(--tw-backdrop-blur,)","var(--tw-backdrop-brightness,)","var(--tw-backdrop-contrast,)","var(--tw-backdrop-grayscale,)","var(--tw-backdrop-hue-rotate,)","var(--tw-backdrop-invert,)","var(--tw-backdrop-opacity,)","var(--tw-backdrop-saturate,)","var(--tw-backdrop-sepia,)"].join(" "),k=()=>B([S("--tw-blur"),S("--tw-brightness"),S("--tw-contrast"),S("--tw-grayscale"),S("--tw-hue-rotate"),S("--tw-invert"),S("--tw-opacity"),S("--tw-saturate"),S("--tw-sepia"),S("--tw-drop-shadow"),S("--tw-drop-shadow-color"),S("--tw-drop-shadow-alpha","100%","<percentage>"),S("--tw-drop-shadow-size")]),z=()=>B([S("--tw-backdrop-blur"),S("--tw-backdrop-brightness"),S("--tw-backdrop-contrast"),S("--tw-backdrop-grayscale"),S("--tw-backdrop-hue-rotate"),S("--tw-backdrop-invert"),S("--tw-backdrop-opacity"),S("--tw-backdrop-saturate"),S("--tw-backdrop-sepia")]);t.functional("filter",v=>{if(!v.modifier){if(v.value===null)return[k(),l("filter",a)];if(v.value.kind==="arbitrary")return[l("filter",v.value.value)];switch(v.value.value){case"none":return[l("filter","none")]}}}),t.functional("backdrop-filter",v=>{if(!v.modifier){if(v.value===null)return[z(),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)];if(v.value.kind==="arbitrary")return[l("-webkit-backdrop-filter",v.value.value),l("backdrop-filter",v.value.value)];switch(v.value.value){case"none":return[l("-webkit-backdrop-filter","none"),l("backdrop-filter","none")]}}}),r("blur",{themeKeys:["--blur"],handle:v=>[k(),l("--tw-blur",`blur(${v})`),l("filter",a)],staticValues:{none:[k(),l("--tw-blur"," "),l("filter",a)]}}),r("backdrop-blur",{themeKeys:["--backdrop-blur","--blur"],handle:v=>[z(),l("--tw-backdrop-blur",`blur(${v})`),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)],staticValues:{none:[z(),l("--tw-backdrop-blur"," "),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)]}}),r("brightness",{themeKeys:["--brightness"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,handle:v=>[k(),l("--tw-brightness",`brightness(${v})`),l("filter",a)]}),r("backdrop-brightness",{themeKeys:["--backdrop-brightness","--brightness"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,handle:v=>[z(),l("--tw-backdrop-brightness",`brightness(${v})`),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)]}),o("brightness",()=>[{values:["0","50","75","90","95","100","105","110","125","150","200"],valueThemeKeys:["--brightness"]}]),o("backdrop-brightness",()=>[{values:["0","50","75","90","95","100","105","110","125","150","200"],valueThemeKeys:["--backdrop-brightness","--brightness"]}]),r("contrast",{themeKeys:["--contrast"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,handle:v=>[k(),l("--tw-contrast",`contrast(${v})`),l("filter",a)]}),r("backdrop-contrast",{themeKeys:["--backdrop-contrast","--contrast"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,handle:v=>[z(),l("--tw-backdrop-contrast",`contrast(${v})`),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)]}),o("contrast",()=>[{values:["0","50","75","100","125","150","200"],valueThemeKeys:["--contrast"]}]),o("backdrop-contrast",()=>[{values:["0","50","75","100","125","150","200"],valueThemeKeys:["--backdrop-contrast","--contrast"]}]),r("grayscale",{themeKeys:["--grayscale"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,defaultValue:"100%",handle:v=>[k(),l("--tw-grayscale",`grayscale(${v})`),l("filter",a)]}),r("backdrop-grayscale",{themeKeys:["--backdrop-grayscale","--grayscale"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,defaultValue:"100%",handle:v=>[z(),l("--tw-backdrop-grayscale",`grayscale(${v})`),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)]}),o("grayscale",()=>[{values:["0","25","50","75","100"],valueThemeKeys:["--grayscale"],hasDefaultValue:!0}]),o("backdrop-grayscale",()=>[{values:["0","25","50","75","100"],valueThemeKeys:["--backdrop-grayscale","--grayscale"],hasDefaultValue:!0}]),r("hue-rotate",{supportsNegative:!0,themeKeys:["--hue-rotate"],handleBareValue:({value:v})=>T(v)?`${v}deg`:null,handle:v=>[k(),l("--tw-hue-rotate",`hue-rotate(${v})`),l("filter",a)]}),r("backdrop-hue-rotate",{supportsNegative:!0,themeKeys:["--backdrop-hue-rotate","--hue-rotate"],handleBareValue:({value:v})=>T(v)?`${v}deg`:null,handle:v=>[z(),l("--tw-backdrop-hue-rotate",`hue-rotate(${v})`),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)]}),o("hue-rotate",()=>[{values:["0","15","30","60","90","180"],valueThemeKeys:["--hue-rotate"]}]),o("backdrop-hue-rotate",()=>[{values:["0","15","30","60","90","180"],valueThemeKeys:["--backdrop-hue-rotate","--hue-rotate"]}]),r("invert",{themeKeys:["--invert"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,defaultValue:"100%",handle:v=>[k(),l("--tw-invert",`invert(${v})`),l("filter",a)]}),r("backdrop-invert",{themeKeys:["--backdrop-invert","--invert"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,defaultValue:"100%",handle:v=>[z(),l("--tw-backdrop-invert",`invert(${v})`),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)]}),o("invert",()=>[{values:["0","25","50","75","100"],valueThemeKeys:["--invert"],hasDefaultValue:!0}]),o("backdrop-invert",()=>[{values:["0","25","50","75","100"],valueThemeKeys:["--backdrop-invert","--invert"],hasDefaultValue:!0}]),r("saturate",{themeKeys:["--saturate"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,handle:v=>[k(),l("--tw-saturate",`saturate(${v})`),l("filter",a)]}),r("backdrop-saturate",{themeKeys:["--backdrop-saturate","--saturate"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,handle:v=>[z(),l("--tw-backdrop-saturate",`saturate(${v})`),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)]}),o("saturate",()=>[{values:["0","50","100","150","200"],valueThemeKeys:["--saturate"]}]),o("backdrop-saturate",()=>[{values:["0","50","100","150","200"],valueThemeKeys:["--backdrop-saturate","--saturate"]}]),r("sepia",{themeKeys:["--sepia"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,defaultValue:"100%",handle:v=>[k(),l("--tw-sepia",`sepia(${v})`),l("filter",a)]}),r("backdrop-sepia",{themeKeys:["--backdrop-sepia","--sepia"],handleBareValue:({value:v})=>T(v)?`${v}%`:null,defaultValue:"100%",handle:v=>[z(),l("--tw-backdrop-sepia",`sepia(${v})`),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)]}),o("sepia",()=>[{values:["0","50","100"],valueThemeKeys:["--sepia"],hasDefaultValue:!0}]),o("backdrop-sepia",()=>[{values:["0","50","100"],valueThemeKeys:["--backdrop-sepia","--sepia"],hasDefaultValue:!0}]),n("drop-shadow-none",[k,["--tw-drop-shadow"," "],["filter",a]]),t.functional("drop-shadow",v=>{let C;if(v.modifier&&(v.modifier.kind==="arbitrary"?C=v.modifier.value:T(v.modifier.value)&&(C=`${v.modifier.value}%`)),!v.value){let K=e.get(["--drop-shadow"]),j=e.resolve(null,["--drop-shadow"]);return K===null||j===null?void 0:[k(),l("--tw-drop-shadow-alpha",C),...rn("--tw-drop-shadow-size",K,C,V=>`var(--tw-drop-shadow-color, ${V})`),l("--tw-drop-shadow",L(j,",").map(V=>`drop-shadow(${V})`).join(" ")),l("filter",a)]}if(v.value.kind==="arbitrary"){let K=v.value.value;switch(v.value.dataType??X(K,["color"])){case"color":return K=Z(K,v.modifier,e),K===null?void 0:[k(),l("--tw-drop-shadow-color",ee(K,"var(--tw-drop-shadow-alpha)")),l("--tw-drop-shadow","var(--tw-drop-shadow-size)")];default:return v.modifier&&!C?void 0:[k(),l("--tw-drop-shadow-alpha",C),...rn("--tw-drop-shadow-size",K,C,j=>`var(--tw-drop-shadow-color, ${j})`),l("--tw-drop-shadow","var(--tw-drop-shadow-size)"),l("filter",a)]}}{let K=e.get([`--drop-shadow-${v.value.value}`]),j=e.resolve(v.value.value,["--drop-shadow"]);if(K&&j)return v.modifier&&!C?void 0:C?[k(),l("--tw-drop-shadow-alpha",C),...rn("--tw-drop-shadow-size",K,C,V=>`var(--tw-drop-shadow-color, ${V})`),l("--tw-drop-shadow","var(--tw-drop-shadow-size)"),l("filter",a)]:[k(),l("--tw-drop-shadow-alpha",C),...rn("--tw-drop-shadow-size",K,C,V=>`var(--tw-drop-shadow-color, ${V})`),l("--tw-drop-shadow",L(j,",").map(V=>`drop-shadow(${V})`).join(" ")),l("filter",a)]}{let K=Q(v,e,["--drop-shadow-color","--color"]);if(K)return K==="inherit"?[k(),l("--tw-drop-shadow-color","inherit"),l("--tw-drop-shadow","var(--tw-drop-shadow-size)")]:[k(),l("--tw-drop-shadow-color",ee(K,"var(--tw-drop-shadow-alpha)")),l("--tw-drop-shadow","var(--tw-drop-shadow-size)")]}}),o("drop-shadow",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--drop-shadow-color","--color"],modifiers:Array.from({length:21},(v,C)=>`${C*5}`)},{valueThemeKeys:["--drop-shadow"]}]),r("backdrop-opacity",{themeKeys:["--backdrop-opacity","--opacity"],handleBareValue:({value:v})=>nn(v)?`${v}%`:null,handle:v=>[z(),l("--tw-backdrop-opacity",`opacity(${v})`),l("-webkit-backdrop-filter",m),l("backdrop-filter",m)]}),o("backdrop-opacity",()=>[{values:Array.from({length:21},(v,C)=>`${C*5}`),valueThemeKeys:["--backdrop-opacity","--opacity"]}])}{let a=`var(--tw-ease, ${e.resolve(null,["--default-transition-timing-function"])??"ease"})`,m=`var(--tw-duration, ${e.resolve(null,["--default-transition-duration"])??"0s"})`;r("transition",{defaultValue:"color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, --tw-gradient-from, --tw-gradient-via, --tw-gradient-to, opacity, box-shadow, transform, translate, scale, rotate, filter, -webkit-backdrop-filter, backdrop-filter, display, content-visibility, overlay, pointer-events",themeKeys:["--transition-property"],handle:k=>[l("transition-property",k),l("transition-timing-function",a),l("transition-duration",m)],staticValues:{none:[l("transition-property","none")],all:[l("transition-property","all"),l("transition-timing-function",a),l("transition-duration",m)],colors:[l("transition-property","color, background-color, border-color, outline-color, text-decoration-color, fill, stroke, --tw-gradient-from, --tw-gradient-via, --tw-gradient-to"),l("transition-timing-function",a),l("transition-duration",m)],opacity:[l("transition-property","opacity"),l("transition-timing-function",a),l("transition-duration",m)],shadow:[l("transition-property","box-shadow"),l("transition-timing-function",a),l("transition-duration",m)],transform:[l("transition-property","transform, translate, scale, rotate"),l("transition-timing-function",a),l("transition-duration",m)]}}),n("transition-discrete",[["transition-behavior","allow-discrete"]]),n("transition-normal",[["transition-behavior","normal"]]),r("delay",{handleBareValue:({value:k})=>T(k)?`${k}ms`:null,themeKeys:["--transition-delay"],handle:k=>[l("transition-delay",k)]});{let k=()=>B([S("--tw-duration")]);n("duration-initial",[k,["--tw-duration","initial"]]),t.functional("duration",z=>{if(z.modifier||!z.value)return;let v=null;if(z.value.kind==="arbitrary"?v=z.value.value:(v=e.resolve(z.value.fraction??z.value.value,["--transition-duration"]),v===null&&T(z.value.value)&&(v=`${z.value.value}ms`)),v!==null)return[k(),l("--tw-duration",v),l("transition-duration",v)]})}o("delay",()=>[{values:["75","100","150","200","300","500","700","1000"],valueThemeKeys:["--transition-delay"]}]),o("duration",()=>[{values:["75","100","150","200","300","500","700","1000"],valueThemeKeys:["--transition-duration"]}])}{let a=()=>B([S("--tw-ease")]);r("ease",{themeKeys:["--ease"],handle:m=>[a(),l("--tw-ease",m),l("transition-timing-function",m)],staticValues:{initial:[a(),l("--tw-ease","initial")],linear:[a(),l("--tw-ease","linear"),l("transition-timing-function","linear")]}})}n("will-change-auto",[["will-change","auto"]]),n("will-change-scroll",[["will-change","scroll-position"]]),n("will-change-contents",[["will-change","contents"]]),n("will-change-transform",[["will-change","transform"]]),r("will-change",{themeKeys:[],handle:a=>[l("will-change",a)]}),n("content-none",[["--tw-content","none"],["content","none"]]),r("content",{themeKeys:[],handle:a=>[B([S("--tw-content",'""')]),l("--tw-content",a),l("content","var(--tw-content)")]});{let a="var(--tw-contain-size,) var(--tw-contain-layout,) var(--tw-contain-paint,) var(--tw-contain-style,)",m=()=>B([S("--tw-contain-size"),S("--tw-contain-layout"),S("--tw-contain-paint"),S("--tw-contain-style")]);n("contain-none",[["contain","none"]]),n("contain-content",[["contain","content"]]),n("contain-strict",[["contain","strict"]]),n("contain-size",[m,["--tw-contain-size","size"],["contain",a]]),n("contain-inline-size",[m,["--tw-contain-size","inline-size"],["contain",a]]),n("contain-layout",[m,["--tw-contain-layout","layout"],["contain",a]]),n("contain-paint",[m,["--tw-contain-paint","paint"],["contain",a]]),n("contain-style",[m,["--tw-contain-style","style"],["contain",a]]),r("contain",{themeKeys:[],handle:k=>[l("contain",k)]})}n("forced-color-adjust-none",[["forced-color-adjust","none"]]),n("forced-color-adjust-auto",[["forced-color-adjust","auto"]]),i("leading",["--leading","--spacing"],a=>[B([S("--tw-leading")]),l("--tw-leading",a),l("line-height",a)],{staticValues:{none:[B([S("--tw-leading")]),l("--tw-leading","1"),l("line-height","1")]}}),r("tracking",{supportsNegative:!0,themeKeys:["--tracking"],handle:a=>[B([S("--tw-tracking")]),l("--tw-tracking",a),l("letter-spacing",a)]}),n("antialiased",[["-webkit-font-smoothing","antialiased"],["-moz-osx-font-smoothing","grayscale"]]),n("subpixel-antialiased",[["-webkit-font-smoothing","auto"],["-moz-osx-font-smoothing","auto"]]);{let a="var(--tw-ordinal,) var(--tw-slashed-zero,) var(--tw-numeric-figure,) var(--tw-numeric-spacing,) var(--tw-numeric-fraction,)",m=()=>B([S("--tw-ordinal"),S("--tw-slashed-zero"),S("--tw-numeric-figure"),S("--tw-numeric-spacing"),S("--tw-numeric-fraction")]);n("normal-nums",[["font-variant-numeric","normal"]]),n("ordinal",[m,["--tw-ordinal","ordinal"],["font-variant-numeric",a]]),n("slashed-zero",[m,["--tw-slashed-zero","slashed-zero"],["font-variant-numeric",a]]),n("lining-nums",[m,["--tw-numeric-figure","lining-nums"],["font-variant-numeric",a]]),n("oldstyle-nums",[m,["--tw-numeric-figure","oldstyle-nums"],["font-variant-numeric",a]]),n("proportional-nums",[m,["--tw-numeric-spacing","proportional-nums"],["font-variant-numeric",a]]),n("tabular-nums",[m,["--tw-numeric-spacing","tabular-nums"],["font-variant-numeric",a]]),n("diagonal-fractions",[m,["--tw-numeric-fraction","diagonal-fractions"],["font-variant-numeric",a]]),n("stacked-fractions",[m,["--tw-numeric-fraction","stacked-fractions"],["font-variant-numeric",a]])}{let a=()=>B([S("--tw-outline-style","solid")]);t.static("outline-hidden",()=>[l("--tw-outline-style","none"),l("outline-style","none"),q("@media","(forced-colors: active)",[l("outline","2px solid transparent"),l("outline-offset","2px")])]),n("outline-none",[["--tw-outline-style","none"],["outline-style","none"]]),n("outline-solid",[["--tw-outline-style","solid"],["outline-style","solid"]]),n("outline-dashed",[["--tw-outline-style","dashed"],["outline-style","dashed"]]),n("outline-dotted",[["--tw-outline-style","dotted"],["outline-style","dotted"]]),n("outline-double",[["--tw-outline-style","double"],["outline-style","double"]]),t.functional("outline",m=>{if(m.value===null){if(m.modifier)return;let k=e.get(["--default-outline-width"])??"1px";return[a(),l("outline-style","var(--tw-outline-style)"),l("outline-width",k)]}if(m.value.kind==="arbitrary"){let k=m.value.value;switch(m.value.dataType??X(k,["color","length","number","percentage"])){case"length":case"number":case"percentage":return m.modifier?void 0:[a(),l("outline-style","var(--tw-outline-style)"),l("outline-width",k)];default:return k=Z(k,m.modifier,e),k===null?void 0:[l("outline-color",k)]}}{let k=Q(m,e,["--outline-color","--color"]);if(k)return[l("outline-color",k)]}{if(m.modifier)return;let k=e.resolve(m.value.value,["--outline-width"]);if(k)return[a(),l("outline-style","var(--tw-outline-style)"),l("outline-width",k)];if(T(m.value.value))return[a(),l("outline-style","var(--tw-outline-style)"),l("outline-width",`${m.value.value}px`)]}}),o("outline",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--outline-color","--color"],modifiers:Array.from({length:21},(m,k)=>`${k*5}`),hasDefaultValue:!0},{values:["0","1","2","4","8"],valueThemeKeys:["--outline-width"]}]),r("outline-offset",{supportsNegative:!0,themeKeys:["--outline-offset"],handleBareValue:({value:m})=>T(m)?`${m}px`:null,handle:m=>[l("outline-offset",m)]}),o("outline-offset",()=>[{supportsNegative:!0,values:["0","1","2","4","8"],valueThemeKeys:["--outline-offset"]}])}r("opacity",{themeKeys:["--opacity"],handleBareValue:({value:a})=>nn(a)?`${a}%`:null,handle:a=>[l("opacity",a)]}),o("opacity",()=>[{values:Array.from({length:21},(a,m)=>`${m*5}`),valueThemeKeys:["--opacity"]}]),r("underline-offset",{supportsNegative:!0,themeKeys:["--text-underline-offset"],handleBareValue:({value:a})=>T(a)?`${a}px`:null,handle:a=>[l("text-underline-offset",a)],staticValues:{auto:[l("text-underline-offset","auto")]}}),o("underline-offset",()=>[{supportsNegative:!0,values:["0","1","2","4","8"],valueThemeKeys:["--text-underline-offset"]}]),t.functional("text",a=>{if(a.value){if(a.value.kind==="arbitrary"){let m=a.value.value;switch(a.value.dataType??X(m,["color","length","percentage","absolute-size","relative-size"])){case"size":case"length":case"percentage":case"absolute-size":case"relative-size":{if(a.modifier){let k=a.modifier.kind==="arbitrary"?a.modifier.value:e.resolve(a.modifier.value,["--leading"]);if(!k&&ue(a.modifier.value)){let z=e.resolve(null,["--spacing"]);if(!z)return null;k=`calc(${z} * ${a.modifier.value})`}return!k&&a.modifier.value==="none"&&(k="1"),k?[l("font-size",m),l("line-height",k)]:null}return[l("font-size",m)]}default:return m=Z(m,a.modifier,e),m===null?void 0:[l("color",m)]}}{let m=Q(a,e,["--text-color","--color"]);if(m)return[l("color",m)]}{let m=e.resolveWith(a.value.value,["--text"],["--line-height","--letter-spacing","--font-weight"]);if(m){let[k,z={}]=Array.isArray(m)?m:[m];if(a.modifier){let v=a.modifier.kind==="arbitrary"?a.modifier.value:e.resolve(a.modifier.value,["--leading"]);if(!v&&ue(a.modifier.value)){let K=e.resolve(null,["--spacing"]);if(!K)return null;v=`calc(${K} * ${a.modifier.value})`}if(!v&&a.modifier.value==="none"&&(v="1"),!v)return null;let C=[l("font-size",k)];return v&&C.push(l("line-height",v)),C}return typeof z=="string"?[l("font-size",k),l("line-height",z)]:[l("font-size",k),l("line-height",z["--line-height"]?`var(--tw-leading, ${z["--line-height"]})`:void 0),l("letter-spacing",z["--letter-spacing"]?`var(--tw-tracking, ${z["--letter-spacing"]})`:void 0),l("font-weight",z["--font-weight"]?`var(--tw-font-weight, ${z["--font-weight"]})`:void 0)]}}}}),o("text",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--text-color","--color"],modifiers:Array.from({length:21},(a,m)=>`${m*5}`)},{values:[],valueThemeKeys:["--text"],modifiers:[],modifierThemeKeys:["--leading"]}]);let P=()=>B([S("--tw-text-shadow-color"),S("--tw-text-shadow-alpha","100%","<percentage>")]);n("text-shadow-initial",[P,["--tw-text-shadow-color","initial"]]),t.functional("text-shadow",a=>{let m;if(a.modifier&&(a.modifier.kind==="arbitrary"?m=a.modifier.value:T(a.modifier.value)&&(m=`${a.modifier.value}%`)),!a.value){let k=e.get(["--text-shadow"]);return k===null?void 0:[P(),l("--tw-text-shadow-alpha",m),...ke("text-shadow",k,m,z=>`var(--tw-text-shadow-color, ${z})`)]}if(a.value.kind==="arbitrary"){let k=a.value.value;switch(a.value.dataType??X(k,["color"])){case"color":return k=Z(k,a.modifier,e),k===null?void 0:[P(),l("--tw-text-shadow-color",ee(k,"var(--tw-text-shadow-alpha)"))];default:return[P(),l("--tw-text-shadow-alpha",m),...ke("text-shadow",k,m,z=>`var(--tw-text-shadow-color, ${z})`)]}}switch(a.value.value){case"none":return a.modifier?void 0:[P(),l("text-shadow","none")];case"inherit":return a.modifier?void 0:[P(),l("--tw-text-shadow-color","inherit")]}{let k=e.get([`--text-shadow-${a.value.value}`]);if(k)return[P(),l("--tw-text-shadow-alpha",m),...ke("text-shadow",k,m,z=>`var(--tw-text-shadow-color, ${z})`)]}{let k=Q(a,e,["--text-shadow-color","--color"]);if(k)return[P(),l("--tw-text-shadow-color",ee(k,"var(--tw-text-shadow-alpha)"))]}}),o("text-shadow",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--text-shadow-color","--color"],modifiers:Array.from({length:21},(a,m)=>`${m*5}`)},{values:["none"]},{valueThemeKeys:["--text-shadow"],modifiers:Array.from({length:21},(a,m)=>`${m*5}`),hasDefaultValue:e.get(["--text-shadow"])!==null}]);{let a=function(j){return`var(--tw-ring-inset,) 0 0 0 calc(${j} + var(--tw-ring-offset-width)) var(--tw-ring-color, ${C})`},m=function(j){return`inset 0 0 0 ${j} var(--tw-inset-ring-color, currentcolor)`};var ie=a,le=m;let k=["var(--tw-inset-shadow)","var(--tw-inset-ring-shadow)","var(--tw-ring-offset-shadow)","var(--tw-ring-shadow)","var(--tw-shadow)"].join(", "),z="0 0 #0000",v=()=>B([S("--tw-shadow",z),S("--tw-shadow-color"),S("--tw-shadow-alpha","100%","<percentage>"),S("--tw-inset-shadow",z),S("--tw-inset-shadow-color"),S("--tw-inset-shadow-alpha","100%","<percentage>"),S("--tw-ring-color"),S("--tw-ring-shadow",z),S("--tw-inset-ring-color"),S("--tw-inset-ring-shadow",z),S("--tw-ring-inset"),S("--tw-ring-offset-width","0px","<length>"),S("--tw-ring-offset-color","#fff"),S("--tw-ring-offset-shadow",z)]);n("shadow-initial",[v,["--tw-shadow-color","initial"]]),t.functional("shadow",j=>{let V;if(j.modifier&&(j.modifier.kind==="arbitrary"?V=j.modifier.value:T(j.modifier.value)&&(V=`${j.modifier.value}%`)),!j.value){let I=e.get(["--shadow"]);return I===null?void 0:[v(),l("--tw-shadow-alpha",V),...ke("--tw-shadow",I,V,ae=>`var(--tw-shadow-color, ${ae})`),l("box-shadow",k)]}if(j.value.kind==="arbitrary"){let I=j.value.value;switch(j.value.dataType??X(I,["color"])){case"color":return I=Z(I,j.modifier,e),I===null?void 0:[v(),l("--tw-shadow-color",ee(I,"var(--tw-shadow-alpha)"))];default:return[v(),l("--tw-shadow-alpha",V),...ke("--tw-shadow",I,V,ae=>`var(--tw-shadow-color, ${ae})`),l("box-shadow",k)]}}switch(j.value.value){case"none":return j.modifier?void 0:[v(),l("--tw-shadow",z),l("box-shadow",k)];case"inherit":return j.modifier?void 0:[v(),l("--tw-shadow-color","inherit")]}{let I=e.get([`--shadow-${j.value.value}`]);if(I)return[v(),l("--tw-shadow-alpha",V),...ke("--tw-shadow",I,V,ae=>`var(--tw-shadow-color, ${ae})`),l("box-shadow",k)]}{let I=Q(j,e,["--box-shadow-color","--color"]);if(I)return[v(),l("--tw-shadow-color",ee(I,"var(--tw-shadow-alpha)"))]}}),o("shadow",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--box-shadow-color","--color"],modifiers:Array.from({length:21},(j,V)=>`${V*5}`)},{values:["none"]},{valueThemeKeys:["--shadow"],modifiers:Array.from({length:21},(j,V)=>`${V*5}`),hasDefaultValue:e.get(["--shadow"])!==null}]),n("inset-shadow-initial",[v,["--tw-inset-shadow-color","initial"]]),t.functional("inset-shadow",j=>{let V;if(j.modifier&&(j.modifier.kind==="arbitrary"?V=j.modifier.value:T(j.modifier.value)&&(V=`${j.modifier.value}%`)),!j.value){let I=e.get(["--inset-shadow"]);return I===null?void 0:[v(),l("--tw-inset-shadow-alpha",V),...ke("--tw-inset-shadow",I,V,ae=>`var(--tw-inset-shadow-color, ${ae})`),l("box-shadow",k)]}if(j.value.kind==="arbitrary"){let I=j.value.value;switch(j.value.dataType??X(I,["color"])){case"color":return I=Z(I,j.modifier,e),I===null?void 0:[v(),l("--tw-inset-shadow-color",ee(I,"var(--tw-inset-shadow-alpha)"))];default:return[v(),l("--tw-inset-shadow-alpha",V),...ke("--tw-inset-shadow",I,V,ae=>`var(--tw-inset-shadow-color, ${ae})`,"inset "),l("box-shadow",k)]}}switch(j.value.value){case"none":return j.modifier?void 0:[v(),l("--tw-inset-shadow",z),l("box-shadow",k)];case"inherit":return j.modifier?void 0:[v(),l("--tw-inset-shadow-color","inherit")]}{let I=e.get([`--inset-shadow-${j.value.value}`]);if(I)return[v(),l("--tw-inset-shadow-alpha",V),...ke("--tw-inset-shadow",I,V,ae=>`var(--tw-inset-shadow-color, ${ae})`),l("box-shadow",k)]}{let I=Q(j,e,["--box-shadow-color","--color"]);if(I)return[v(),l("--tw-inset-shadow-color",ee(I,"var(--tw-inset-shadow-alpha)"))]}}),o("inset-shadow",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--box-shadow-color","--color"],modifiers:Array.from({length:21},(j,V)=>`${V*5}`)},{values:["none"]},{valueThemeKeys:["--inset-shadow"],modifiers:Array.from({length:21},(j,V)=>`${V*5}`),hasDefaultValue:e.get(["--inset-shadow"])!==null}]),n("ring-inset",[v,["--tw-ring-inset","inset"]]);let C=e.get(["--default-ring-color"])??"currentcolor";t.functional("ring",j=>{if(!j.value){if(j.modifier)return;let V=e.get(["--default-ring-width"])??"1px";return[v(),l("--tw-ring-shadow",a(V)),l("box-shadow",k)]}if(j.value.kind==="arbitrary"){let V=j.value.value;switch(j.value.dataType??X(V,["color","length"])){case"length":return j.modifier?void 0:[v(),l("--tw-ring-shadow",a(V)),l("box-shadow",k)];default:return V=Z(V,j.modifier,e),V===null?void 0:[l("--tw-ring-color",V)]}}{let V=Q(j,e,["--ring-color","--color"]);if(V)return[l("--tw-ring-color",V)]}{if(j.modifier)return;let V=e.resolve(j.value.value,["--ring-width"]);if(V===null&&T(j.value.value)&&(V=`${j.value.value}px`),V)return[v(),l("--tw-ring-shadow",a(V)),l("box-shadow",k)]}}),o("ring",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--ring-color","--color"],modifiers:Array.from({length:21},(j,V)=>`${V*5}`)},{values:["0","1","2","4","8"],valueThemeKeys:["--ring-width"],hasDefaultValue:!0}]),t.functional("inset-ring",j=>{if(!j.value)return j.modifier?void 0:[v(),l("--tw-inset-ring-shadow",m("1px")),l("box-shadow",k)];if(j.value.kind==="arbitrary"){let V=j.value.value;switch(j.value.dataType??X(V,["color","length"])){case"length":return j.modifier?void 0:[v(),l("--tw-inset-ring-shadow",m(V)),l("box-shadow",k)];default:return V=Z(V,j.modifier,e),V===null?void 0:[l("--tw-inset-ring-color",V)]}}{let V=Q(j,e,["--ring-color","--color"]);if(V)return[l("--tw-inset-ring-color",V)]}{if(j.modifier)return;let V=e.resolve(j.value.value,["--ring-width"]);if(V===null&&T(j.value.value)&&(V=`${j.value.value}px`),V)return[v(),l("--tw-inset-ring-shadow",m(V)),l("box-shadow",k)]}}),o("inset-ring",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--ring-color","--color"],modifiers:Array.from({length:21},(j,V)=>`${V*5}`)},{values:["0","1","2","4","8"],valueThemeKeys:["--ring-width"],hasDefaultValue:!0}]);let K="var(--tw-ring-inset,) 0 0 0 var(--tw-ring-offset-width) var(--tw-ring-offset-color)";t.functional("ring-offset",j=>{if(j.value){if(j.value.kind==="arbitrary"){let V=j.value.value;switch(j.value.dataType??X(V,["color","length"])){case"length":return j.modifier?void 0:[l("--tw-ring-offset-width",V),l("--tw-ring-offset-shadow",K)];default:return V=Z(V,j.modifier,e),V===null?void 0:[l("--tw-ring-offset-color",V)]}}{let V=e.resolve(j.value.value,["--ring-offset-width"]);if(V)return j.modifier?void 0:[l("--tw-ring-offset-width",V),l("--tw-ring-offset-shadow",K)];if(T(j.value.value))return j.modifier?void 0:[l("--tw-ring-offset-width",`${j.value.value}px`),l("--tw-ring-offset-shadow",K)]}{let V=Q(j,e,["--ring-offset-color","--color"]);if(V)return[l("--tw-ring-offset-color",V)]}}})}return o("ring-offset",()=>[{values:["current","inherit","transparent"],valueThemeKeys:["--ring-offset-color","--color"],modifiers:Array.from({length:21},(a,m)=>`${m*5}`)},{values:["0","1","2","4","8"],valueThemeKeys:["--ring-offset-width"]}]),t.functional("@container",a=>{let m=null;if(a.value===null?m="inline-size":a.value.kind==="arbitrary"?m=a.value.value:a.value.kind==="named"&&a.value.value==="normal"&&(m="normal"),m!==null)return a.modifier?[l("container-type",m),l("container-name",a.modifier.value)]:[l("container-type",m)]}),o("@container",()=>[{values:["normal"],valueThemeKeys:[],hasDefaultValue:!0}]),t}var Hn=["number","integer","ratio","percentage"];function Jr(e){let t=e.params;return Gr.test(t)?o=>{let n={"--value":{usedSpacingInteger:!1,usedSpacingNumber:!1,themeKeys:new Set,literals:new Set},"--modifier":{usedSpacingInteger:!1,usedSpacingNumber:!1,themeKeys:new Set,literals:new Set}};F(e.nodes,r=>{if(r.kind!=="declaration"||!r.value||!r.value.includes("--value(")&&!r.value.includes("--modifier("))return;let s=Y(r.value);F(s,i=>{if(i.kind!=="function")return;if(i.value==="--spacing"&&!(n["--modifier"].usedSpacingNumber&&n["--value"].usedSpacingNumber))return F(i.nodes,c=>{var f,p;if(c.kind!=="function"||c.value!=="--value"&&c.value!=="--modifier")return;let d=c.value;for(let h of c.nodes)if(h.kind==="word"){if(h.value==="integer")(f=n[d]).usedSpacingInteger||(f.usedSpacingInteger=!0);else if(h.value==="number"&&((p=n[d]).usedSpacingNumber||(p.usedSpacingNumber=!0),n["--modifier"].usedSpacingNumber&&n["--value"].usedSpacingNumber))return R.Stop}}),R.Continue;if(i.value!=="--value"&&i.value!=="--modifier")return;let u=L(G(i.nodes),",");for(let[c,d]of u.entries())d=d.replace(/\\\*/g,"*"),d=d.replace(/--(.*?)\s--(.*?)/g,"--$1-*--$2"),d=d.replace(/\s+/g,""),d=d.replace(/(-\*){2,}/g,"-*"),d[0]==="-"&&d[1]==="-"&&!d.includes("-*")&&(d+="-*"),u[c]=d;i.nodes=Y(u.join(","));for(let c of i.nodes)if(c.kind==="word"&&(c.value[0]==='"'||c.value[0]==="'")&&c.value[0]===c.value[c.value.length-1]){let d=c.value.slice(1,-1);n[i.value].literals.add(d)}else if(c.kind==="word"&&c.value[0]==="-"&&c.value[1]==="-"){let d=c.value.replace(/-\*.*$/g,"");n[i.value].themeKeys.add(d)}else if(c.kind==="word"&&!(c.value[0]==="["&&c.value[c.value.length-1]==="]")&&!Hn.includes(c.value)){console.warn(`Unsupported bare value data type: "${c.value}".
Only valid data types are: ${Hn.map(w=>`"${w}"`).join(", ")}.
`);let d=c.value,f=structuredClone(i),p="\xB6";F(f.nodes,w=>{if(w.kind==="word"&&w.value===d)return R.ReplaceSkip({kind:"word",value:p})});let h="^".repeat(G([c]).length),b=G([f]).indexOf(p),g=["```css",G([i])," ".repeat(b)+h,"```"].join(`
`);console.warn(g)}}),r.value=G(s)}),o.utilities.functional(t.slice(0,-2),r=>{let s=oe(e),i=r.value,u=r.modifier;if(i===null)return;let c=!1,d=!1,f=!1,p=!1,h=new Map,b=!1;if(F([s],(g,w)=>{let $=w.parent;if($?.kind!=="rule"&&$?.kind!=="at-rule"||g.kind!=="declaration"||!g.value)return;let A=!1,y=Y(g.value);if(F(y,x=>{if(x.kind==="function"){if(x.value==="--value"){c=!0;let U=Wt(i,x,o);return U?(d=!0,U.ratio?b=!0:h.set(g,$),R.ReplaceSkip(U.nodes)):(c||(c=!1),A=!0,R.Stop)}else if(x.value==="--modifier"){if(u===null)return A=!0,R.Stop;f=!0;let U=Wt(u,x,o);return U?(p=!0,R.ReplaceSkip(U.nodes)):(f||(f=!1),A=!0,R.Stop)}}}),A)return R.ReplaceSkip([]);g.value=G(y)}),c&&!d||f&&!p||b&&p||u&&!b&&!p)return null;if(b)for(let[g,w]of h){let $=w.nodes.indexOf(g);$!==-1&&w.nodes.splice($,1)}return s.nodes}),o.utilities.suggest(t.slice(0,-2),()=>{let r=[],s=[];for(let[i,{literals:u,usedSpacingNumber:c,usedSpacingInteger:d,themeKeys:f}]of[[r,n["--value"]],[s,n["--modifier"]]]){for(let p of u)i.push(p);if(c)i.push(...zn);else if(d)for(let p of zn)T(p)&&i.push(p);for(let p of o.theme.keysInNamespaces(f))i.push(p.replace(Ao,(h,b,g)=>`${b}.${g}`))}return[{values:r,modifiers:s}]})}:Yr.test(t)?o=>{o.utilities.static(t,()=>e.nodes.map(oe))}:null}function Wt(e,t,o){for(let n of t.nodes){if(e.kind==="named"&&n.kind==="word"&&(n.value[0]==="'"||n.value[0]==='"')&&n.value[n.value.length-1]===n.value[0]&&n.value.slice(1,-1)===e.value)return{nodes:Y(e.value)};if(e.kind==="named"&&n.kind==="word"&&n.value[0]==="-"&&n.value[1]==="-"){let r=n.value;if(r.endsWith("-*")){r=r.slice(0,-2);let s=o.theme.resolve(e.value,[r]);if(s)return{nodes:Y(s)}}else{let s=r.split("-*");if(s.length<=1)continue;let i=[s.shift()],u=o.theme.resolveWith(e.value,i,s);if(u){let[,c={}]=u;{let d=c[s.pop()];if(d)return{nodes:Y(d)}}}}}else if(e.kind==="named"&&n.kind==="word"){if(!Hn.includes(n.value))continue;let r=n.value==="ratio"&&"fraction"in e?e.fraction:e.value;if(!r)continue;let s=X(r,[n.value]);if(s===null)continue;if(s==="ratio"){let[i,u]=L(r,"/");if(!T(i)||!T(u))continue}else if(s==="number"&&!ue(r)||s==="percentage"&&!T(r.slice(0,-1)))continue;return{nodes:Y(r),ratio:s==="ratio"}}else if(e.kind==="arbitrary"&&n.kind==="word"&&n.value[0]==="["&&n.value[n.value.length-1]==="]"){let r=n.value.slice(1,-1);if(r==="*")return{nodes:Y(e.value)};if("dataType"in e&&e.dataType&&e.dataType!==r)continue;if("dataType"in e&&e.dataType)return{nodes:Y(e.value)};if(X(e.value,[r])!==null)return{nodes:Y(e.value)}}}}function ke(e,t,o,n,r=""){let s=!1,i=$n(t,c=>o==null?n(c):c.startsWith("current")?n(ee(c,o)):((c.startsWith("var(")||o.startsWith("var("))&&(s=!0),n(So(c,o))));function u(c){return r?L(c,",").map(d=>r+d).join(","):c}return s?[l(e,u($n(t,n))),J("@supports (color: lab(from red l a b))",[l(e,u(i))])]:[l(e,u(i))]}function rn(e,t,o,n,r=""){let s=!1,i=L(t,",").map(u=>$n(u,c=>o==null?n(c):c.startsWith("current")?n(ee(c,o)):((c.startsWith("var(")||o.startsWith("var("))&&(s=!0),n(So(c,o))))).map(u=>`drop-shadow(${u})`).join(" ");return s?[l(e,r+L(t,",").map(u=>`drop-shadow(${$n(u,n)})`).join(" ")),J("@supports (color: lab(from red l a b))",[l(e,r+i)])]:[l(e,r+i)]}var Yn={"--alpha":Qr,"--spacing":ei,"--theme":ni,theme:ti};function Qr(e,t,o,...n){let[r,s]=L(o,"/").map(i=>i.trim());if(!r||!s)throw new Error(`The --alpha(\u2026) function requires a color and an alpha value, e.g.: \`--alpha(${r||"var(--my-color)"} / ${s||"50%"})\``);if(n.length>0)throw new Error(`The --alpha(\u2026) function only accepts one argument, e.g.: \`--alpha(${r||"var(--my-color)"} / ${s||"50%"})\``);return ee(r,s)}function ei(e,t,o,...n){if(!o)throw new Error("The --spacing(\u2026) function requires an argument, but received none.");if(n.length>0)throw new Error(`The --spacing(\u2026) function only accepts a single argument, but received ${n.length+1}.`);let r=e.theme.resolve(null,["--spacing"]);if(!r)throw new Error("The --spacing(\u2026) function requires that the `--spacing` theme variable exists, but it was not found.");return`calc(${r} * ${o})`}function ni(e,t,o,...n){if(!o.startsWith("--"))throw new Error("The --theme(\u2026) function can only be used with CSS variables from your theme.");let r=!1;o.endsWith(" inline")&&(r=!0,o=o.slice(0,-7)),t.kind==="at-rule"&&(r=!0);let s=e.resolveThemeValue(o,r);if(!s){if(n.length>0)return n.join(", ");throw new Error(`Could not resolve value for theme function: \`theme(${o})\`. Consider checking if the variable name is correct or provide a fallback value to silence this error.`)}if(n.length===0)return s;let i=n.join(", ");if(i==="initial")return s;if(s==="initial")return i;if(s.startsWith("var(")||s.startsWith("theme(")||s.startsWith("--theme(")){let u=Y(s);return ri(u,i),G(u)}return s}function ti(e,t,o,...n){o=oi(o);let r=e.resolveThemeValue(o);if(!r&&n.length>0)return n.join(", ");if(!r)throw new Error(`Could not resolve value for theme function: \`theme(${o})\`. Consider checking if the path is correct or provide a fallback value to silence this error.`);return r}var Lt=new RegExp(Object.keys(Yn).map(e=>`${e}\\(`).join("|"));function nt(e,t){let o=0;return F(e,n=>{if(n.kind==="declaration"&&n.value&&Lt.test(n.value)){o|=8,n.value=Dt(n.value,n,t);return}n.kind==="at-rule"&&(n.name==="@media"||n.name==="@custom-media"||n.name==="@container"||n.name==="@supports")&&Lt.test(n.params)&&(o|=8,n.params=Dt(n.params,n,t))}),o}function Dt(e,t,o){let n=Y(e);return F(n,r=>{if(r.kind==="function"&&r.value in Yn){let s=L(G(r.nodes).trim(),",").map(u=>u.trim()),i=Yn[r.value](o,t,...s);return R.Replace(Y(i))}}),G(n)}function oi(e){if(e[0]!=="'"&&e[0]!=='"')return e;let t="",o=e[0];for(let n=1;n<e.length-1;n++){let r=e[n],s=e[n+1];r==="\\"&&(s===o||s==="\\")?(t+=s,n++):t+=r}return t}function ri(e,t){F(e,o=>{if(o.kind==="function"&&!(o.value!=="var"&&o.value!=="theme"&&o.value!=="--theme"))if(o.nodes.length===1)o.nodes.push({kind:"word",value:`, ${t}`});else{let n=o.nodes[o.nodes.length-1];n.kind==="word"&&n.value==="initial"&&(n.value=t)}})}function Co(e,t){let o=e.length,n=t.length,r=o<n?o:n;for(let s=0;s<r;s++){let i=e.charCodeAt(s),u=t.charCodeAt(s);if(i>=48&&i<=57&&u>=48&&u<=57){let c=s,d=s+1,f=s,p=s+1;for(i=e.charCodeAt(d);i>=48&&i<=57;)i=e.charCodeAt(++d);for(u=t.charCodeAt(p);u>=48&&u<=57;)u=t.charCodeAt(++p);let h=e.slice(c,d),b=t.slice(f,p),g=Number(h)-Number(b);if(g)return g;if(h<b)return-1;if(h>b)return 1;continue}if(i!==u)return i-u}return e.length-t.length}function ii(e){if(e[0]!=="["||e[e.length-1]!=="]")return null;let t=1,o=t,n=e.length-1;for(;Te(e.charCodeAt(t));)t++;{for(o=t;t<n;t++){let f=e.charCodeAt(t);if(f===92){t++;continue}if(!(f>=65&&f<=90)&&!(f>=97&&f<=122)&&!(f>=48&&f<=57)&&!(f===45||f===95))break}if(o===t)return null}let r=e.slice(o,t);for(;Te(e.charCodeAt(t));)t++;if(t===n)return{attribute:r,operator:null,quote:null,value:null,sensitivity:null};let s=null,i=e.charCodeAt(t);if(i===61)s="=",t++;else if((i===126||i===124||i===94||i===36||i===42)&&e.charCodeAt(t+1)===61)s=e[t]+"=",t+=2;else return null;for(;Te(e.charCodeAt(t));)t++;if(t===n)return null;let u="",c=null;if(i=e.charCodeAt(t),i===39||i===34){c=e[t],t++,o=t;for(let f=t;f<n;f++){let p=e.charCodeAt(f);p===i?t=f+1:p===92&&f++}u=e.slice(o,t-1)}else{for(o=t;t<n&&!Te(e.charCodeAt(t));)t++;u=e.slice(o,t)}for(;Te(e.charCodeAt(t));)t++;if(t===n)return{attribute:r,operator:s,quote:c,value:u,sensitivity:null};let d=null;switch(e.charCodeAt(t)){case 105:case 73:{d="i",t++;break}case 115:case 83:{d="s",t++;break}default:return null}for(;Te(e.charCodeAt(t));)t++;return t!==n?null:{attribute:r,operator:s,quote:c,value:u,sensitivity:d}}function Te(e){switch(e){case 32:case 9:case 10:case 13:return!0;default:return!1}}function Re(e,t=null){return Array.isArray(e)&&e.length===2&&typeof e[1]=="object"&&typeof e[1]!==null?t?e[1][t]??null:e[0]:Array.isArray(e)&&t===null?e.join(", "):typeof e=="string"&&t===null?e:null}function li(e,{theme:t},o){for(let n of o){let r=Sn([n]);r&&e.theme.clearNamespace(`--${r}`,4)}for(let[n,r]of ai(t)){if(typeof r!="string"&&typeof r!="number")continue;if(typeof r=="string"&&(r=r.replace(/<alpha-value>/g,"1")),n[0]==="opacity"&&(typeof r=="number"||typeof r=="string")){let i=typeof r=="string"?parseFloat(r):r;i>=0&&i<=1&&(r=i*100+"%")}let s=Sn(n);s&&e.theme.add(`--${s}`,""+r,7)}if(Object.hasOwn(t,"fontFamily")){let n=5;{let r=Re(t.fontFamily.sans);r&&e.theme.hasDefault("--font-sans")&&(e.theme.add("--default-font-family",r,n),e.theme.add("--default-font-feature-settings",Re(t.fontFamily.sans,"fontFeatureSettings")??"normal",n),e.theme.add("--default-font-variation-settings",Re(t.fontFamily.sans,"fontVariationSettings")??"normal",n))}{let r=Re(t.fontFamily.mono);r&&e.theme.hasDefault("--font-mono")&&(e.theme.add("--default-mono-font-family",r,n),e.theme.add("--default-mono-font-feature-settings",Re(t.fontFamily.mono,"fontFeatureSettings")??"normal",n),e.theme.add("--default-mono-font-variation-settings",Re(t.fontFamily.mono,"fontVariationSettings")??"normal",n))}}return t}function ai(e){let t=[];return jo(e,[],(o,n)=>{if(ci(o))return t.push([n,o]),1;if(di(o)){t.push([n,o[0]]);for(let r of Reflect.ownKeys(o[1]))t.push([[...n,`-${r}`],o[1][r]]);return 1}if(Array.isArray(o)&&o.every(r=>typeof r=="string"))return n[0]==="fontSize"?(t.push([n,o[0]]),o.length>=2&&t.push([[...n,"-line-height"],o[1]])):t.push([n,o.join(", ")]),1}),t}var si=/^[a-zA-Z0-9-_%/\.]+$/;function Sn(e){if(e[0]==="container")return null;e=e.slice(),e[0]==="animation"&&(e[0]="animate"),e[0]==="aspectRatio"&&(e[0]="aspect"),e[0]==="borderRadius"&&(e[0]="radius"),e[0]==="boxShadow"&&(e[0]="shadow"),e[0]==="colors"&&(e[0]="color"),e[0]==="containers"&&(e[0]="container"),e[0]==="fontFamily"&&(e[0]="font"),e[0]==="fontSize"&&(e[0]="text"),e[0]==="letterSpacing"&&(e[0]="tracking"),e[0]==="lineHeight"&&(e[0]="leading"),e[0]==="maxWidth"&&(e[0]="container"),e[0]==="screens"&&(e[0]="breakpoint"),e[0]==="transitionTimingFunction"&&(e[0]="ease");for(let t of e)if(!si.test(t))return null;return e.map((t,o,n)=>t==="1"&&o!==n.length-1?"":t).map(t=>t.replaceAll(".","_").replace(/([a-z])([A-Z])/g,(o,n,r)=>`${n}-${r.toLowerCase()}`)).filter((t,o)=>t!=="DEFAULT"||o!==e.length-1).join("-")}function ci(e){return typeof e=="number"||typeof e=="string"}function di(e){if(!Array.isArray(e)||e.length!==2||typeof e[0]!="string"&&typeof e[0]!="number"||e[1]===void 0||e[1]===null||typeof e[1]!="object")return!1;for(let t of Reflect.ownKeys(e[1]))if(typeof t!="string"||typeof e[1][t]!="string"&&typeof e[1][t]!="number")return!1;return!0}function jo(e,t=[],o){for(let n of Reflect.ownKeys(e)){let r=e[n];if(r==null)continue;let s=[...t,n],i=o(r,s)??0;if(i!==1&&(i===2||!(!Array.isArray(r)&&typeof r!="object")&&jo(r,s,o)===2))return 2}}var ui=/^(?<value>[-+]?(?:\d*\.)?\d+)(?<unit>[a-z]+|%)?$/i,He=new W(e=>{let t=ui.exec(e);if(!t)return null;let o=t.groups?.value;if(o===void 0)return null;let n=Number(o);if(Number.isNaN(n))return null;let r=t.groups?.unit;return r===void 0?[n,null]:[n,r]});function hi(e,t=null){let o=!1,n=Y(e);return F(n,{exit(r){if(r.kind==="word"&&r.value!=="0"){let s=pi(r.value,t);return s===null||s===r.value?void 0:(o=!0,R.ReplaceSkip(de(s)))}else if(r.kind==="function"&&(r.value==="calc"||r.value==="")){if(r.nodes.length!==5)return;let s=He.get(r.nodes[0].value),i=r.nodes[2].value,u=He.get(r.nodes[4].value);if(i==="*"&&(s?.[0]===0&&s?.[1]===null||u?.[0]===0&&u?.[1]===null))return o=!0,R.ReplaceSkip(de("0"));if(s===null||u===null)return;switch(i){case"*":{if(s[1]===u[1]||s[1]===null&&u[1]!==null||s[1]!==null&&u[1]===null)return o=!0,R.ReplaceSkip(de(`${s[0]*u[0]}${s[1]??""}`));break}case"+":{if(s[1]===u[1])return o=!0,R.ReplaceSkip(de(`${s[0]+u[0]}${s[1]??""}`));break}case"-":{if(s[1]===u[1])return o=!0,R.ReplaceSkip(de(`${s[0]-u[0]}${s[1]??""}`));break}case"/":{if(u[0]!==0&&(s[1]===null&&u[1]===null||s[1]!==null&&u[1]===null))return o=!0,R.ReplaceSkip(de(`${s[0]/u[0]}${s[1]??""}`));break}}}}}),o?G(n):e}function pi(e,t=null){let o=He.get(e);if(o===null)return null;let[n,r]=o;if(r===null)return`${n}`;if(n===0&&Ve(e))return"0";switch(r.toLowerCase()){case"in":return`${n*96}px`;case"cm":return`${n*96/2.54}px`;case"mm":return`${n*96/2.54/10}px`;case"q":return`${n*96/2.54/10/4}px`;case"pc":return`${n*96/6}px`;case"pt":return`${n*96/72}px`;case"rem":return t!==null?`${n*t}px`:null;case"grad":return`${n*.9}deg`;case"rad":return`${n*180/Math.PI}deg`;case"turn":return`${n*360}deg`;case"ms":return`${n/1e3}s`;case"khz":return`${n*1e3}hz`;default:return`${n}${r}`}}function It(e,t="top",o="right",n="bottom",r="left"){return Eo(`${e}-${t}`,`${e}-${o}`,`${e}-${n}`,`${e}-${r}`)}function Eo(e="top",t="right",o="bottom",n="left"){return{1:[[e,0],[t,0],[o,0],[n,0]],2:[[e,0],[t,1],[o,0],[n,1]],3:[[e,0],[t,1],[o,2],[n,1]],4:[[e,0],[t,1],[o,2],[n,3]]}}function Ae(e,t){return{1:[[e,0],[t,0]],2:[[e,0],[t,1]]}}var Pt={inset:Eo(),margin:It("margin"),padding:It("padding"),gap:Ae("row-gap","column-gap")},Bt={"inset-block":Ae("top","bottom"),"inset-inline":Ae("left","right"),"margin-block":Ae("margin-top","margin-bottom"),"margin-inline":Ae("margin-left","margin-right"),"padding-block":Ae("padding-top","padding-bottom"),"padding-inline":Ae("padding-left","padding-right")},qt={"border-block":["border-bottom","border-top"],"border-block-color":["border-bottom-color","border-top-color"],"border-block-style":["border-bottom-style","border-top-style"],"border-block-width":["border-bottom-width","border-top-width"],"border-inline":["border-left","border-right"],"border-inline-color":["border-left-color","border-right-color"],"border-inline-style":["border-left-style","border-right-style"],"border-inline-width":["border-left-width","border-right-width"]};function fi(e,t){if(t&2){if(e.property in Bt){let o=L(e.value," ");return Bt[e.property][o.length]?.map(([n,r])=>l(n,o[r],e.important))}if(e.property in qt)return qt[e.property]?.map(o=>l(o,e.value,e.important))}if(e.property in Pt){let o=L(e.value," ");return Pt[e.property][o.length]?.map(([n,r])=>l(n,o[r],e.important))}return null}function mi(e){return{kind:"combinator",value:e}}function gi(e,t){return{kind:"function",value:e,nodes:t}}function xe(e){return{kind:"selector",value:e}}function ki(e){return{kind:"separator",value:e}}function bi(e){return{kind:"value",value:e}}function $e(e){let t="";for(let o of e)switch(o.kind){case"combinator":case"selector":case"separator":case"value":{t+=o.value;break}case"function":t+=o.value+"("+$e(o.nodes)+")"}return t}var Ht=92,vi=93,Yt=41,wi=58,Gt=44,xi=34,yi=46,Xt=62,Zt=10,$i=35,Jt=91,Qt=40,eo=43,zi=39,no=32,to=9,oo=126,Si=38,Ai=42;function Ye(e){e=e.replaceAll(`\r
`,`
`);let t=[],o=[],n=null,r="",s;for(let i=0;i<e.length;i++){let u=e.charCodeAt(i);switch(u){case Gt:case Xt:case Zt:case no:case eo:case to:case oo:{if(r.length>0){let h=xe(r);n?n.nodes.push(h):t.push(h),r=""}let c=i,d=i+1;for(;d<e.length&&(s=e.charCodeAt(d),!(s!==Gt&&s!==Xt&&s!==Zt&&s!==no&&s!==eo&&s!==to&&s!==oo));d++);i=d-1;let f=e.slice(c,d),p=f.trim()===","?ki(f):mi(f);n?n.nodes.push(p):t.push(p);break}case Qt:{let c=gi(r,[]);if(r="",c.value!==":not"&&c.value!==":where"&&c.value!==":has"&&c.value!==":is"){let d=i+1,f=0;for(let h=i+1;h<e.length;h++){if(s=e.charCodeAt(h),s===Qt){f++;continue}if(s===Yt){if(f===0){i=h;break}f--}}let p=i;c.nodes.push(bi(e.slice(d,p))),r="",i=p,n?n.nodes.push(c):t.push(c);break}n?n.nodes.push(c):t.push(c),o.push(c),n=c;break}case Yt:{let c=o.pop();if(r.length>0){let d=xe(r);c.nodes.push(d),r=""}o.length>0?n=o[o.length-1]:n=null;break}case yi:case wi:case $i:{if(r.length>0){let c=xe(r);n?n.nodes.push(c):t.push(c)}r=e[i];break}case Jt:{if(r.length>0){let f=xe(r);n?n.nodes.push(f):t.push(f)}r="";let c=i,d=0;for(let f=i+1;f<e.length;f++){if(s=e.charCodeAt(f),s===Jt){d++;continue}if(s===vi){if(d===0){i=f;break}d--}}r+=e.slice(c,i+1);break}case zi:case xi:{let c=i;for(let d=i+1;d<e.length;d++)if(s=e.charCodeAt(d),s===Ht)d+=1;else if(s===u){i=d;break}r+=e.slice(c,i+1);break}case Si:case Ai:{if(r.length>0){let c=xe(r);n?n.nodes.push(c):t.push(c),r=""}n?n.nodes.push(xe(e[i])):t.push(xe(e[i]));break}case Ht:{r+=e[i]+e[i+1],i+=1;break}default:r+=e[i]}}return r.length>0&&t.push(xe(r)),t}function he(e,t){for(let o in e)delete e[o];return Object.assign(e,t)}function An(e){let t=[];for(let o of L(e,".")){if(!o.includes("[")){t.push(o);continue}let n=0;for(;;){let r=o.indexOf("[",n),s=o.indexOf("]",r);if(r===-1||s===-1)break;r>n&&t.push(o.slice(n,r)),t.push(o.slice(r+1,s)),n=s+1}n<=o.length-1&&t.push(o.slice(n))}return t}function tt(e){var o,n,r,s,i,u,c,d,f,p,h,b,g;let t=e;return(o=t.storage)[hn]??(o[hn]=Ci()),(n=t.storage)[pn]??(n[pn]=Ei(t)),(r=t.storage)[fn]??(r[fn]=Ni()),(s=t.storage)[mn]??(s[mn]=Ki()),(i=t.storage)[gn]??(i[gn]=Fi()),(u=t.storage)[Ie]??(u[Ie]=Di(t)),(c=t.storage)[kn]??(c[kn]=Bi(t)),(d=t.storage)[re]??(d[re]=ol(t)),(f=t.storage)[Pe]??(f[Pe]=il()),(p=t.storage)[Oe]??(p[Oe]=ll(t)),(h=t.storage)[Be]??(h[Be]=al(t)),(b=t.storage)[Ke]??(b[Ke]=sl(t)),(g=t.storage)[bn]??(g[bn]=cl(t)),t}var hn=Symbol();function Ci(){return new W(e=>new W(t=>({rem:e,features:t})))}function ji(e,t){let o=0;return t?.collapse&&(o|=1),t?.logicalToPhysical&&(o|=2),tt(e).storage[hn].get(t?.rem??null).get(o)}var pn=Symbol();function Ei(e){return new W(t=>new W(o=>({features:o,designSystem:e,signatureOptions:t})))}function Vi(e,t,o){let n=0;return o?.collapse&&(n|=1),tt(e).storage[pn].get(t).get(n)}function Ti(e,t,o){let n=ji(e,o),r=Vi(e,n,o),s=tt(e),i=new Set,u=s.storage[fn].get(r);for(let c of t)i.add(u.get(c));return i.size<=1||!(r.features&1)?Array.from(i):Ri(r,Array.from(i))}function Ri(e,t){if(t.length<=1)return t;let o=e.designSystem,n=new W(u=>new W(c=>new Set)),r=e.designSystem.theme.prefix?`${e.designSystem.theme.prefix}:`:"";for(let u of t){let c=L(u,":"),d=c.pop(),f=d.endsWith("!");f&&(d=d.slice(0,-1));let p=c.length>0?`${c.join(":")}:`:"",h=f?"!":"";n.get(p).get(h).add(`${r}${d}`)}let s=new Set;for(let[u,c]of n.entries())for(let[d,f]of c.entries())for(let p of i(Array.from(f)))r&&p.startsWith(r)&&(p=p.slice(r.length)),s.add(`${u}${p}${d}`);return Array.from(s);function i(u){let c=e.signatureOptions,d=o.storage[Oe].get(c),f=o.storage[Pe].get(c),p=u.map(A=>d.get(A)).map(A=>{let y=null;for(let[x,U]of A)for(let E of U){let N=f.get(x).get(E);if(y===null?y=new Set(N):y=io(y,N),y.size===0)return y}return y}),h=new W(A=>new Set([A])),b=Array.from(p);for(let A=0;A<b.length;A++){let y=b[A];for(let x=A+1;x<b.length;x++){let U=b[x];for(let E of y)if(U.has(E)){h.get(A).add(x),h.get(x).add(A);break}}}if(h.size===0)return u;let g=new W(A=>A.split(",").map(Number));for(let A of h.values()){let y=Array.from(A).sort((x,U)=>x-U);g.get(y.join(","))}let w=new Set(u),$=new Set;for(let A of g.values())for(let y of ul(A)){if(y.some(E=>$.has(u[E])))continue;let x=y.flatMap(E=>p[E]).reduce(io),U=o.storage[re].get(c).get(y.map(E=>u[E]).sort((E,N)=>E.localeCompare(N)).join(" "));for(let E of x)if(o.storage[re].get(c).get(E)===U){for(let N of y)$.add(u[N]);w.add(E);break}}for(let A of $)w.delete(A);return Array.from(w)}}var fn=Symbol();function Ni(){return new W(e=>{let t=e.designSystem,o=t.theme.prefix?`${t.theme.prefix}:`:"",n=t.storage[mn].get(e),r=t.storage[gn].get(e);return new W((s,i)=>{for(let u of t.parseCandidate(s)){let c=u.variants.slice().reverse().flatMap(p=>n.get(p)),d=u.important;if(d||c.length>0){let p=i.get(t.printCandidate({...u,variants:[],important:!1}));return t.theme.prefix!==null&&c.length>0&&(p=p.slice(o.length)),c.length>0&&(p=`${c.map(h=>t.printVariant(h)).join(":")}:${p}`),d&&(p+="!"),t.theme.prefix!==null&&c.length>0&&(p=`${o}${p}`),p}let f=r.get(s);if(f!==s)return f}return s})})}var Oi=[Li,el,nl,Zi],mn=Symbol();function Ki(){return new W(e=>new W(t=>{let o=[t];for(let n of Oi)for(let r of o.splice(0)){let s=n(De(r),e);if(Array.isArray(s)){o.push(...s);continue}else o.push(s)}return o}))}var Ui=[_i,Wi,qi,Yi,Xi,Ji,Qi,tl],gn=Symbol();function Fi(){return new W(e=>{let t=e.designSystem;return new W(o=>{for(let n of t.parseCandidate(o)){let r=Mr(n);for(let i of Ui)r=i(r,e);let s=t.printCandidate(r);if(o!==s)return s}return o})})}var Mi=["t","tr","r","br","b","bl","l","tl"];function _i(e){if(e.kind==="static"&&e.root.startsWith("bg-gradient-to-")){let t=e.root.slice(15);return Mi.includes(t)&&(e.root=`bg-linear-to-${t}`),e}return e}function Wi(e,t){let o=t.designSystem.storage[Ie];if(e.kind==="arbitrary"){let[n,r]=o(e.value,e.modifier===null?1:0);n!==e.value&&(e.value=n,r!==null&&(e.modifier=r))}else if(e.kind==="functional"&&e.value?.kind==="arbitrary"){let[n,r]=o(e.value.value,e.modifier===null?1:0);n!==e.value.value&&(e.value.value=n,r!==null&&(e.modifier=r))}return e}function Li(e,t){let o=t.designSystem.storage[Ie],n=jn(e);for(let[r]of n)if(r.kind==="arbitrary"){let[s]=o(r.selector,2);s!==r.selector&&(r.selector=s)}else if(r.kind==="functional"&&r.value?.kind==="arbitrary"){let[s]=o(r.value.value,2);s!==r.value.value&&(r.value.value=s)}return e}var Ie=Symbol();function Di(e){return t(e);function t(o){function n(u,c=0){let d=Y(u);if(c&2)return[ln(d,i),null];let f=0,p=0;if(F(d,b=>{b.kind==="function"&&b.value==="theme"&&(f+=1,F(b.nodes,g=>g.kind==="separator"&&g.value.includes(",")?R.Stop:g.kind==="word"&&g.value==="/"?(p+=1,R.Stop):R.Skip))}),f===0)return[u,null];if(p===0)return[ln(d,s),null];if(p>1)return[ln(d,i),null];let h=null;return[ln(d,(b,g)=>{let w=L(b,"/").map($=>$.trim());if(w.length>2)return null;if(d.length===1&&w.length===2&&c&1){let[$,A]=w;if(/^\d+%$/.test(A))h={kind:"named",value:A.slice(0,-1)};else if(/^0?\.\d+$/.test(A)){let y=Number(A)*100;h={kind:Number.isInteger(y)?"named":"arbitrary",value:y.toString()}}else h={kind:"arbitrary",value:A};b=$}return s(b,g)||i(b,g)}),h]}function r(u,c=!0){let d=`--${Sn(An(u))}`;return o.theme.get([d])?c&&o.theme.prefix?`--${o.theme.prefix}-${d.slice(2)}`:d:null}function s(u,c){let d=r(u);if(d)return c?`var(${d}, ${c})`:`var(${d})`;let f=An(u);if(f[0]==="spacing"&&o.theme.get(["--spacing"])){let p=f[1];return ue(p)?`--spacing(${p})`:null}return null}function i(u,c){let d=L(u,"/").map(h=>h.trim());u=d.shift();let f=r(u,!1);if(!f)return null;let p=d.length>0?`/${d.join("/")}`:"";return c?`--theme(${f}${p}, ${c})`:`--theme(${f}${p})`}return n}}function ln(e,t){return F(e,(o,n)=>{if(o.kind==="function"&&o.value==="theme"){if(o.nodes.length<1)return;o.nodes[0].kind==="separator"&&o.nodes[0].value.trim()===""&&o.nodes.shift();let r=o.nodes[0];if(r.kind!=="word")return;let s=r.value,i=1;for(let d=i;d<o.nodes.length&&!o.nodes[d].value.includes(",");d++)s+=G([o.nodes[d]]),i=d+1;s=Ii(s);let u=o.nodes.slice(i+1),c=u.length>0?t(s,G(u)):t(s);if(c===null)return;if(n.parent){let d=n.parent.nodes.indexOf(o)-1;for(;d!==-1;){let f=n.parent.nodes[d];if(f.kind==="separator"&&f.value.trim()===""){d-=1;continue}/^[-+*/]$/.test(f.value.trim())&&(c=`(${c})`);break}}return R.Replace(Y(c))}}),G(e)}function Ii(e){if(e[0]!=="'"&&e[0]!=='"')return e;let t="",o=e[0];for(let n=1;n<e.length-1;n++){let r=e[n],s=e[n+1];r==="\\"&&(s===o||s==="\\")?(t+=s,n++):t+=r}return t}function*jn(e){function*t(o,n=null){yield[o,n],o.kind==="compound"&&(yield*t(o.variant,o))}yield*t(e,null)}function be(e,t){return e.parseCandidate(e.theme.prefix&&!t.startsWith(`${e.theme.prefix}:`)?`${e.theme.prefix}:${t}`:t)}function Pi(e,t){let o=e.printCandidate(t);return e.theme.prefix&&o.startsWith(`${e.theme.prefix}:`)?o.slice(e.theme.prefix.length+1):o}var kn=Symbol();function Bi(e){let t=e.resolveThemeValue("--spacing");if(t===void 0)return null;let o=He.get(t);if(!o)return null;let[n,r]=o;return new W(s=>{let i=He.get(s);if(!i)return null;let[u,c]=i;return c!==r?null:u/n})}function qi(e,t){if(e.kind!=="arbitrary"&&!(e.kind==="functional"&&e.value?.kind==="arbitrary"))return e;let o=t.designSystem,n=o.storage[Be].get(t.signatureOptions),r=o.storage[re].get(t.signatureOptions),s=o.printCandidate(e),i=r.get(s);if(typeof i!="string")return e;for(let c of u(i,e)){let d=o.printCandidate(c);if(r.get(d)===i&&Hi(o,e,c))return c}return e;function*u(c,d){let f=n.get(c);if(!(f.length>1)){if(f.length===0&&d.modifier){let p={...d,modifier:null},h=r.get(o.printCandidate(p));if(typeof h=="string")for(let b of u(h,p))yield Object.assign({},b,{modifier:d.modifier})}if(f.length===1)for(let p of be(o,f[0]))yield p;else if(f.length===0){let p=d.kind==="arbitrary"?d.value:d.value?.value??null;if(p===null)return;let h=o.storage[kn]?.get(p)??null,b="";h!==null&&h<0&&(b="-",h=Math.abs(h));for(let g of Array.from(o.utilities.keys("functional")).sort((w,$)=>+(w[0]==="-")-+($[0]==="-"))){b&&(g=`${b}${g}`);for(let w of be(o,`${g}-${p}`))yield w;if(d.modifier)for(let w of be(o,`${g}-${p}${d.modifier}`))yield w;if(h!==null){for(let w of be(o,`${g}-${h}`))yield w;if(d.modifier)for(let w of be(o,`${g}-${h}${xn(d.modifier)}`))yield w}for(let w of be(o,`${g}-[${p}]`))yield w;if(d.modifier)for(let w of be(o,`${g}-[${p}]${xn(d.modifier)}`))yield w}}}}}function Hi(e,t,o){let n=null;if(t.kind==="functional"&&t.value?.kind==="arbitrary"&&t.value.value.includes("var(--")?n=t.value.value:t.kind==="arbitrary"&&t.value.includes("var(--")&&(n=t.value),n===null)return!0;let r=e.candidatesToCss([e.printCandidate(o)]).join(`
`),s=!0;return F(Y(n),i=>{if(i.kind==="function"&&i.value==="var"){let u=i.nodes[0].value;if(!new RegExp(`var\\(${u}[,)]\\s*`,"g").test(r)||r.includes(`${u}:`))return s=!1,R.Stop}}),s}function Yi(e,t){if(e.kind!=="functional"||e.value?.kind!=="named")return e;let o=t.designSystem,n=o.storage[Be].get(t.signatureOptions),r=o.storage[re].get(t.signatureOptions),s=o.printCandidate(e),i=r.get(s);if(typeof i!="string")return e;for(let c of u(i,e)){let d=o.printCandidate(c);if(r.get(d)===i)return c}return e;function*u(c,d){let f=n.get(c);if(!(f.length>1)){if(f.length===0&&d.modifier){let p={...d,modifier:null},h=r.get(o.printCandidate(p));if(typeof h=="string")for(let b of u(h,p))yield Object.assign({},b,{modifier:d.modifier})}if(f.length===1)for(let p of be(o,f[0]))yield p}}}var Gi=new Map([["order-none","order-0"],["break-words","wrap-break-word"]]);function Xi(e,t){let o=t.designSystem,n=o.storage[re].get(t.signatureOptions),r=Pi(o,e),s=Gi.get(r)??null;if(s===null)return e;let i=n.get(r);if(typeof i!="string")return e;let u=n.get(s);if(typeof u!="string"||i!==u)return e;let[c]=be(o,s);return c}function Zi(e,t){let o=t.designSystem,n=o.storage[Ke],r=o.storage[bn],s=jn(e);for(let[i]of s){if(i.kind==="compound")continue;let u=o.printVariant(i),c=n.get(u);if(typeof c!="string")continue;let d=r.get(c);if(d.length!==1)continue;let f=d[0],p=o.parseVariant(f);p!==null&&he(i,p)}return e}function Ji(e,t){let o=t.designSystem,n=o.storage[re].get(t.signatureOptions);if(e.kind==="functional"&&e.value?.kind==="arbitrary"&&e.value.dataType!==null){let r=o.printCandidate({...e,value:{...e.value,dataType:null}});n.get(o.printCandidate(e))===n.get(r)&&(e.value.dataType=null)}return e}function Qi(e,t){if(e.kind!=="functional"||e.value?.kind!=="arbitrary")return e;let o=t.designSystem,n=o.storage[re].get(t.signatureOptions),r=n.get(o.printCandidate(e));if(r===null)return e;for(let s of Vo(e))if(n.get(o.printCandidate({...e,value:s}))===r)return e.value=s,e;return e}function el(e){let t=jn(e);for(let[o]of t)if(o.kind==="functional"&&o.root==="data"&&o.value?.kind==="arbitrary"&&!o.value.value.includes("="))o.value={kind:"named",value:o.value.value};else if(o.kind==="functional"&&o.root==="aria"&&o.value?.kind==="arbitrary"&&(o.value.value.endsWith("=true")||o.value.value.endsWith('="true"')||o.value.value.endsWith("='true'"))){let[n,r]=L(o.value.value,"=");if(n[n.length-1]==="~"||n[n.length-1]==="|"||n[n.length-1]==="^"||n[n.length-1]==="$"||n[n.length-1]==="*")continue;o.value={kind:"named",value:o.value.value.slice(0,o.value.value.indexOf("="))}}else o.kind==="functional"&&o.root==="supports"&&o.value?.kind==="arbitrary"&&/^[a-z-][a-z0-9-]*$/i.test(o.value.value)&&(o.value={kind:"named",value:o.value.value});return e}function*Vo(e,t=e.value?.value??"",o=new Set){if(o.has(t))return;if(o.add(t),yield{kind:"named",value:t,fraction:null},t.endsWith("%")&&ue(t.slice(0,-1))&&(yield{kind:"named",value:t.slice(0,-1),fraction:null}),t.includes("/")){let[s,i]=t.split("/");T(s)&&T(i)&&(yield{kind:"named",value:s,fraction:`${s}/${i}`})}let n=new Set;for(let s of t.matchAll(/(\d+\/\d+)|(\d+\.?\d+)/g))n.add(s[0].trim());let r=Array.from(n).sort((s,i)=>s.length-i.length);for(let s of r)yield*Vo(e,s,o)}function ro(e){return!e.some(t=>t.kind==="separator"&&t.value.trim()===",")}function an(e){let t=e.value.trim();return e.kind==="selector"&&t[0]==="["&&t[t.length-1]==="]"}function nl(e,t){let o=[e],n=t.designSystem,r=n.storage[Ke],s=jn(e);for(let[i,u]of s)if(i.kind==="compound"&&(i.root==="has"||i.root==="not"||i.root==="in")&&i.modifier!==null&&"modifier"in i.variant&&(i.variant.modifier=i.modifier,i.modifier=null),i.kind==="arbitrary"){if(i.relative)continue;let c=Ye(i.selector.trim());if(!ro(c))continue;if(u===null&&c.length===3&&c[0].kind==="selector"&&c[0].value==="&"&&c[1].kind==="combinator"&&c[1].value.trim()===">"&&c[2].kind==="selector"&&c[2].value==="*"){he(i,n.parseVariant("*"));continue}if(u===null&&c.length===3&&c[0].kind==="selector"&&c[0].value==="&"&&c[1].kind==="combinator"&&c[1].value.trim()===""&&c[2].kind==="selector"&&c[2].value==="*"){he(i,n.parseVariant("**"));continue}if(u===null&&c.length===3&&c[1].kind==="combinator"&&c[1].value.trim()===""&&c[2].kind==="selector"&&c[2].value==="&"){c.pop(),c.pop(),he(i,n.parseVariant(`in-[${$e(c)}]`));continue}if(u===null&&c[0].kind==="selector"&&(c[0].value==="@media"||c[0].value==="@supports")){let h=r.get(n.printVariant(i)),b=Y($e(c)),g=!1;if(F(b,w=>{if(w.kind==="word"&&w.value==="not")return g=!0,R.Replace([])}),b=Y(G(b)),F(b,w=>{w.kind==="separator"&&w.value!==" "&&w.value.trim()===""&&(w.value=" ")}),g){let w=n.parseVariant(`not-[${G(b)}]`);if(w===null)continue;let $=r.get(n.printVariant(w));if(h===$){he(i,w);continue}}}let d=null;u===null&&c.length===3&&c[0].kind==="selector"&&c[0].value.trim()==="&"&&c[1].kind==="combinator"&&c[1].value.trim()===">"&&c[2].kind==="selector"&&(an(c[2])||c[2].value[0]===":")&&(c=[c[2]],d=n.parseVariant("*")),u===null&&c.length===3&&c[0].kind==="selector"&&c[0].value.trim()==="&"&&c[1].kind==="combinator"&&c[1].value.trim()===""&&c[2].kind==="selector"&&(an(c[2])||c[2].value[0]===":")&&(c=[c[2]],d=n.parseVariant("**"));let f=c.filter(h=>!(h.kind==="selector"&&h.value.trim()==="&"));if(f.length!==1)continue;let p=f[0];if(p.kind==="function"&&p.value===":is"){if(!ro(p.nodes)||p.nodes.length!==1||!an(p.nodes[0]))continue;p=p.nodes[0]}if(p.kind==="function"&&p.value[0]===":"||p.kind==="selector"&&p.value[0]===":"){let h=p,b=!1;if(h.kind==="function"&&h.value===":not"){if(b=!0,h.nodes.length!==1||h.nodes[0].kind!=="selector"&&h.nodes[0].kind!=="function"||h.nodes[0].value[0]!==":")continue;h=h.nodes[0]}let g=($=>{if($===":nth-child"&&h.kind==="function"&&h.nodes.length===1&&h.nodes[0].kind==="value"&&h.nodes[0].value==="odd")return b?(b=!1,"even"):"odd";if($===":nth-child"&&h.kind==="function"&&h.nodes.length===1&&h.nodes[0].kind==="value"&&h.nodes[0].value==="even")return b?(b=!1,"odd"):"even";for(let[A,y]of[[":nth-child","nth"],[":nth-last-child","nth-last"],[":nth-of-type","nth-of-type"],[":nth-last-of-type","nth-of-last-type"]])if($===A&&h.kind==="function"&&h.nodes.length===1)return h.nodes.length===1&&h.nodes[0].kind==="value"&&T(h.nodes[0].value)?`${y}-${h.nodes[0].value}`:`${y}-[${$e(h.nodes)}]`;if(b){let A=r.get(n.printVariant(i)),y=r.get(`not-[${$}]`);if(A===y)return`[&${$}]`}return null})(h.value);if(g===null){if(d)return he(i,{kind:"arbitrary",selector:p.value,relative:!1}),[d,i];continue}b&&(g=`not-${g}`);let w=n.parseVariant(g);if(w===null)continue;he(i,w)}else if(an(p)){let h=ii(p.value);if(h===null)continue;if(h.attribute.startsWith("data-")){let b=h.attribute.slice(5);he(i,{kind:"functional",root:"data",modifier:null,value:h.value===null?{kind:"named",value:b}:{kind:"arbitrary",value:`${b}${h.operator}${h.quote??""}${h.value}${h.quote??""}${h.sensitivity?` ${h.sensitivity}`:""}`}})}else if(h.attribute.startsWith("aria-")){let b=h.attribute.slice(5);he(i,{kind:"functional",root:"aria",modifier:null,value:h.value===null?{kind:"arbitrary",value:b}:h.operator==="="&&h.value==="true"&&h.sensitivity===null?{kind:"named",value:b}:{kind:"arbitrary",value:`${h.attribute}${h.operator}${h.quote??""}${h.value}${h.quote??""}${h.sensitivity?` ${h.sensitivity}`:""}`}})}else he(i,{kind:"arbitrary",selector:p.value,relative:!1})}if(d)return[d,i]}return o}function tl(e,t){if(e.kind!=="functional"&&e.kind!=="arbitrary"||e.modifier===null)return e;let o=t.designSystem,n=o.storage[re].get(t.signatureOptions),r=n.get(o.printCandidate(e)),s=e.modifier;if(r===n.get(o.printCandidate({...e,modifier:null})))return e.modifier=null,e;{let i={kind:"named",value:s.value.endsWith("%")?s.value.includes(".")?`${Number(s.value.slice(0,-1))}`:s.value.slice(0,-1):s.value,fraction:null};if(r===n.get(o.printCandidate({...e,modifier:i})))return e.modifier=i,e}{let i={kind:"named",value:`${parseFloat(s.value)*100}`,fraction:null};if(r===n.get(o.printCandidate({...e,modifier:i})))return e.modifier=i,e}return e}var re=Symbol();function ol(e){return new W(t=>new W(o=>{try{o=e.theme.prefix&&!o.startsWith(e.theme.prefix)?`${e.theme.prefix}:${o}`:o;let n=[H(".x",[q("@apply",o)])];return dl(e,()=>{for(let r of e.parseCandidate(o))e.compileAstNodes(r,1);Xe(n,e)}),To(e,n,t),pe(n)}catch{return Symbol()}}))}function To(e,t,o){let{rem:n}=o;return F(t,{enter(r,s){if(r.kind==="declaration"){if(r.value===void 0||r.property==="--tw-sort")return R.Replace([]);if(r.property.startsWith("--tw-")&&(s.parent?.nodes??[]).some(i=>i.kind==="declaration"&&r.value===i.value&&r.important===i.important&&!i.property.startsWith("--tw-")))return R.Replace([]);if(o.features&1){let i=fi(r,o.features);if(i)return R.Replace(i)}r.value.includes("var(")&&(r.value=rl(r.value,e)),r.value=hi(r.value,n),r.value=Ee(r.value)}else{if(r.kind==="context"||r.kind==="at-root")return R.Replace(r.nodes);if(r.kind==="comment")return R.Replace([]);if(r.kind==="at-rule"&&r.name==="@property")return R.Replace([])}},exit(r){(r.kind==="rule"||r.kind==="at-rule")&&r.nodes.sort((s,i)=>s.kind!=="declaration"||i.kind!=="declaration"?0:s.property.localeCompare(i.property))}}),t}function rl(e,t){let o=!1,n=Y(e),r=new Set;return F(n,s=>{if(s.kind!=="function"||s.value!=="var"||s.nodes.length!==1&&s.nodes.length<3)return;let i=s.nodes[0].value;t.theme.prefix&&i.startsWith(`--${t.theme.prefix}-`)&&(i=i.slice(`--${t.theme.prefix}-`.length));let u=t.resolveThemeValue(i);if(!r.has(i)&&(r.add(i),u!==void 0&&(s.nodes.length===1&&(o=!0,s.nodes.push(...Y(`,${u}`))),s.nodes.length>=3))){let c=G(s.nodes),d=`${s.nodes[0].value},${u}`;if(c===d)return o=!0,R.Replace(Y(u))}}),o?G(n):e}var Pe=Symbol();function il(){return new W(e=>new W(t=>new W(o=>new Set)))}var Oe=Symbol();function ll(e){return new W(t=>new W(o=>{let n=new W(s=>new Set);e.theme.prefix&&!o.startsWith(e.theme.prefix)&&(o=`${e.theme.prefix}:${o}`);let r=e.parseCandidate(o);return r.length===0||F(To(e,e.compileAstNodes(r[0]).map(s=>oe(s.node)),t),s=>{s.kind==="declaration"&&(n.get(s.property).add(s.value),e.storage[Pe].get(t).get(s.property).get(s.value).add(o))}),n}))}var Be=Symbol();function al(e){return new W(t=>{let o=e.storage[re].get(t),n=new W(()=>[]);for(let[r,s]of e.getClassList()){let i=o.get(r);if(typeof i=="string"){if(r[0]==="-"&&r.endsWith("-0")){let u=o.get(r.slice(1));if(typeof u=="string"&&i===u)continue}n.get(i).push(r),e.storage[Oe].get(t).get(r);for(let u of s.modifiers){if(ue(u))continue;let c=`${r}/${u}`,d=o.get(c);typeof d=="string"&&(n.get(d).push(c),e.storage[Oe].get(t).get(c))}}}return n})}var Ke=Symbol();function sl(e){return new W(t=>{try{t=e.theme.prefix&&!t.startsWith(e.theme.prefix)?`${e.theme.prefix}:${t}`:t;let o=[H(".x",[q("@apply",`${t}:flex`)])];return Xe(o,e),F(o,n=>{if(n.kind==="at-rule"&&n.params.includes(" "))n.params=n.params.replaceAll(" ","");else if(n.kind==="rule"){let r=Ye(n.selector),s=!1;F(r,i=>{if(i.kind==="separator"&&i.value!==" ")i.value=i.value.trim(),s=!0;else if(i.kind==="function"&&i.value===":is"){if(i.nodes.length===1)return s=!0,R.Replace(i.nodes);if(i.nodes.length===2&&i.nodes[0].kind==="selector"&&i.nodes[0].value==="*"&&i.nodes[1].kind==="selector"&&i.nodes[1].value[0]===":")return s=!0,R.Replace(i.nodes[1])}else i.kind==="function"&&i.value[0]===":"&&i.nodes[0]?.kind==="selector"&&i.nodes[0]?.value[0]===":"&&(s=!0,i.nodes.unshift({kind:"selector",value:"*"}))}),s&&(n.selector=$e(r))}}),pe(o)}catch{return Symbol()}})}var bn=Symbol();function cl(e){let t=e.storage[Ke],o=new W(()=>[]);for(let[n,r]of e.variants.entries())if(r.kind==="static"){let s=t.get(n);if(typeof s!="string")continue;o.get(s).push(n)}return o}function dl(e,t){let o=e.theme.values.get,n=new Set;e.theme.values.get=r=>{let s=o.call(e.theme.values,r);return s===void 0||s.options&1&&(n.add(s),s.options&=-2),s};try{return t()}finally{e.theme.values.get=o;for(let r of n)r.options|=1}}function*ul(e){let t=e.length,o=1n<<BigInt(t);for(let n=t;n>=2;n--){let r=(1n<<BigInt(n))-1n;for(;r<o;){let s=[];for(let c=0;c<t;c++)r>>BigInt(c)&1n&&s.push(e[c]);yield s;let i=r&-r,u=r+i;r=((u^r)>>2n)/i|u}}}function io(e,t){if(typeof e.intersection=="function")return e.intersection(t);if(e.size===0||t.size===0)return new Set;let o=new Set(e);for(let n of t)o.has(n)||o.delete(n);return o}var hl=/^\d+\/\d+$/;function pl(e){let t=new W(n=>({name:n,utility:n,fraction:!1,modifiers:[]}));for(let n of e.utilities.keys("static")){if(e.utilities.getCompletions(n).length===0)continue;let r=t.get(n);r.fraction=!1,r.modifiers=[]}for(let n of e.utilities.keys("functional")){let r=e.utilities.getCompletions(n);for(let s of r)for(let i of s.values){let u=i!==null&&hl.test(i),c=i===null?n:`${n}-${i}`,d=t.get(c);if(d.utility=n,d.fraction||(d.fraction=u),d.modifiers.push(...s.modifiers),s.supportsNegative){let f=t.get(`-${c}`);f.utility=`-${n}`,f.fraction||(f.fraction=u),f.modifiers.push(...s.modifiers)}d.modifiers=Array.from(new Set(d.modifiers))}}if(t.size===0)return[];let o=Array.from(t.values());return o.sort((n,r)=>Co(n.name,r.name)),fl(o)}function fl(e){let t=[],o=null,n=new Map,r=new W(()=>[]);for(let i of e){let{utility:u,fraction:c}=i;o||(o={utility:u,items:[]},n.set(u,o)),u!==o.utility&&(t.push(o),o={utility:u,items:[]},n.set(u,o)),c?r.get(u).push(i):o.items.push(i)}o&&t[t.length-1]!==o&&t.push(o);for(let[i,u]of r){let c=n.get(i);c&&c.items.push(...u)}let s=[];for(let i of t)for(let u of i.items)s.push([u.name,{modifiers:u.modifiers}]);return s}function ml(e){let t=[];for(let[n,r]of e.variants.entries()){let s=function({value:c,modifier:d}={}){let f=n;c&&(f+=i?`-${c}`:c),d&&(f+=`/${d}`);let p=e.parseVariant(f);if(!p)return[];let h=H(".__placeholder__",[]);if(Vn(h,p,e.variants)===null)return[];let b=[];return F(h.nodes,{exit(g,w){if(g.kind!=="rule"&&g.kind!=="at-rule"||g.nodes.length>0)return;let $=w.path();$.push(g),$.sort((x,U)=>{let E=x.kind==="at-rule",N=U.kind==="at-rule";return E&&!N?-1:!E&&N?1:0});let A=$.flatMap(x=>x.kind==="rule"?x.selector==="&"?[]:[x.selector]:x.kind==="at-rule"?[`${x.name} ${x.params}`]:[]),y="";for(let x=A.length-1;x>=0;x--)y=y===""?A[x]:`${A[x]} { ${y} }`;b.push(y)}}),b};var o=s;if(r.kind==="arbitrary")continue;let i=n!=="@",u=e.variants.getCompletions(n);switch(r.kind){case"static":{t.push({name:n,values:u,isArbitrary:!1,hasDash:i,selectors:s});break}case"functional":{t.push({name:n,values:u,isArbitrary:!0,hasDash:i,selectors:s});break}case"compound":{t.push({name:n,values:u,isArbitrary:!0,hasDash:i,selectors:s});break}}}return t}function gl(e,t){let{astNodes:o,nodeSorting:n}=En(Array.from(t),e),r=new Map(t.map(i=>[i,null])),s=0n;for(let i of o){let u=n.get(i)?.candidate;u&&r.set(u,r.get(u)??s++)}return t.map(i=>[i,r.get(i)??null])}var Ro=/^@?[a-z0-9][a-zA-Z0-9_-]*(?<![_-])$/,kl=class{constructor(){fe(this,"compareFns",new Map);fe(this,"variants",new Map);fe(this,"completions",new Map);fe(this,"groupOrder",null);fe(this,"lastOrder",0)}static(e,t,{compounds:o,order:n}={}){this.set(e,{kind:"static",applyFn:t,compoundsWith:0,compounds:o??2,order:n})}fromAst(e,t,o){let n=[],r=!1;F(t,s=>{s.kind==="rule"?n.push(s.selector):s.kind==="at-rule"&&s.name==="@variant"?r=!0:s.kind==="at-rule"&&s.name!=="@slot"&&n.push(`${s.name} ${s.params}`)}),this.static(e,s=>{let i=t.map(oe);r&&ot(i,o),No(i,s.nodes),s.nodes=i},{compounds:Ge(n)})}functional(e,t,{compounds:o,order:n}={}){this.set(e,{kind:"functional",applyFn:t,compoundsWith:0,compounds:o??2,order:n})}compound(e,t,o,{compounds:n,order:r}={}){this.set(e,{kind:"compound",applyFn:o,compoundsWith:t,compounds:n??2,order:r})}group(e,t){this.groupOrder=this.nextOrder(),t&&this.compareFns.set(this.groupOrder,t),e(),this.groupOrder=null}has(e){return this.variants.has(e)}get(e){return this.variants.get(e)}kind(e){return this.variants.get(e)?.kind}compoundsWith(e,t){let o=this.variants.get(e),n=typeof t=="string"?this.variants.get(t):t.kind==="arbitrary"?{compounds:Ge([t.selector])}:this.variants.get(t.root);return!(!o||!n||o.kind!=="compound"||n.compounds===0||o.compoundsWith===0||(o.compoundsWith&n.compounds)===0)}suggest(e,t){this.completions.set(e,t)}getCompletions(e){return this.completions.get(e)?.()??[]}compare(e,t){if(e===t)return 0;if(e===null)return-1;if(t===null)return 1;if(e.kind==="arbitrary"&&t.kind==="arbitrary")return e.selector<t.selector?-1:1;if(e.kind==="arbitrary")return 1;if(t.kind==="arbitrary")return-1;let o=this.variants.get(e.root).order,n=this.variants.get(t.root).order,r=o-n;if(r!==0)return r;if(e.kind==="compound"&&t.kind==="compound"){let c=this.compare(e.variant,t.variant);return c!==0?c:e.modifier&&t.modifier?e.modifier.value<t.modifier.value?-1:1:e.modifier?1:t.modifier?-1:0}let s=this.compareFns.get(o);if(s!==void 0)return s(e,t);if(e.root!==t.root)return e.root<t.root?-1:1;let i=e.value,u=t.value;return i===null?-1:u===null||i.kind==="arbitrary"&&u.kind!=="arbitrary"?1:i.kind!=="arbitrary"&&u.kind==="arbitrary"||i.value<u.value?-1:1}keys(){return this.variants.keys()}entries(){return this.variants.entries()}set(e,{kind:t,applyFn:o,compounds:n,compoundsWith:r,order:s}){let i=this.variants.get(e);i?Object.assign(i,{kind:t,applyFn:o,compounds:n}):(s===void 0&&(this.lastOrder=this.nextOrder(),s=this.lastOrder),this.variants.set(e,{kind:t,applyFn:o,order:s,compoundsWith:r,compounds:n}))}nextOrder(){return this.groupOrder??this.lastOrder+1}};function Ge(e){let t=0;for(let o of e){if(o[0]==="@"){if(!o.startsWith("@media")&&!o.startsWith("@supports")&&!o.startsWith("@container"))return 0;t|=1;continue}if(o.includes("::"))return 0;t|=2}return t}function bl(e){let t=new kl;function o(d,f,{compounds:p}={}){p=p??Ge(f),t.static(d,h=>{h.nodes=f.map(b=>J(b,h.nodes))},{compounds:p})}o("*",[":is(& > *)"],{compounds:0}),o("**",[":is(& *)"],{compounds:0});function n(d,f){return f.map(p=>{p=p.trim();let h=L(p," ");return h[0]==="not"?h.slice(1).join(" "):d==="@container"?h[0][0]==="("?`not ${p}`:h[1]==="not"?`${h[0]} ${h.slice(2).join(" ")}`:`${h[0]} not ${h.slice(1).join(" ")}`:`not ${p}`})}let r=["@media","@supports","@container"];function s(d){for(let f of r){if(f!==d.name)continue;let p=L(d.params,",");return p.length>1?null:(p=n(d.name,p),q(d.name,p.join(", ")))}return null}function i(d){return d.includes("::")?null:`&:not(${L(d,",").map(f=>(f=f.replaceAll("&","*"),f)).join(", ")})`}t.compound("not",3,(d,f)=>{if(f.variant.kind==="arbitrary"&&f.variant.relative||f.modifier)return null;let p=!1;if(F([d],(h,b)=>{if(h.kind!=="rule"&&h.kind!=="at-rule"||h.nodes.length>0)return R.Continue;let g=[],w=[],$=b.path();$.push(h);for(let y of $)y.kind==="at-rule"?g.push(y):y.kind==="rule"&&w.push(y);if(g.length>1||w.length>1)return R.Stop;let A=[];for(let y of w){let x=i(y.selector);if(!x)return p=!1,R.Stop;A.push(H(x,[]))}for(let y of g){let x=s(y);if(!x)return p=!1,R.Stop;A.push(x)}return Object.assign(d,H("&",A)),p=!0,R.Skip}),d.kind==="rule"&&d.selector==="&"&&d.nodes.length===1&&Object.assign(d,d.nodes[0]),!p)return null}),t.suggest("not",()=>Array.from(t.keys()).filter(d=>t.compoundsWith("not",d))),t.compound("group",2,(d,f)=>{if(f.variant.kind==="arbitrary"&&f.variant.relative)return null;let p=f.modifier?`:where(.${e.prefix?`${e.prefix}\\:`:""}group\\/${f.modifier.value})`:`:where(.${e.prefix?`${e.prefix}\\:`:""}group)`,h=!1;if(F([d],(b,g)=>{if(b.kind!=="rule")return R.Continue;for(let $ of g.path())if($.kind==="rule")return h=!1,R.Stop;let w=b.selector.replaceAll("&",p);L(w,",").length>1&&(w=`:is(${w})`),b.selector=`&:is(${w} *)`,h=!0}),!h)return null}),t.suggest("group",()=>Array.from(t.keys()).filter(d=>t.compoundsWith("group",d))),t.compound("peer",2,(d,f)=>{if(f.variant.kind==="arbitrary"&&f.variant.relative)return null;let p=f.modifier?`:where(.${e.prefix?`${e.prefix}\\:`:""}peer\\/${f.modifier.value})`:`:where(.${e.prefix?`${e.prefix}\\:`:""}peer)`,h=!1;if(F([d],(b,g)=>{if(b.kind!=="rule")return R.Continue;for(let $ of g.path())if($.kind==="rule")return h=!1,R.Stop;let w=b.selector.replaceAll("&",p);L(w,",").length>1&&(w=`:is(${w})`),b.selector=`&:is(${w} ~ *)`,h=!0}),!h)return null}),t.suggest("peer",()=>Array.from(t.keys()).filter(d=>t.compoundsWith("peer",d))),o("first-letter",["&::first-letter"]),o("first-line",["&::first-line"]),o("marker",["& *::marker","&::marker","& *::-webkit-details-marker","&::-webkit-details-marker"]),o("selection",["& *::selection","&::selection"]),o("file",["&::file-selector-button"]),o("placeholder",["&::placeholder"]),o("backdrop",["&::backdrop"]),o("details-content",["&::details-content"]);{let d=function(){return B([q("@property","--tw-content",[l("syntax",'"*"'),l("initial-value",'""'),l("inherits","false")])])};var u=d;t.static("before",f=>{f.nodes=[H("&::before",[d(),l("content","var(--tw-content)"),...f.nodes])]},{compounds:0}),t.static("after",f=>{f.nodes=[H("&::after",[d(),l("content","var(--tw-content)"),...f.nodes])]},{compounds:0})}o("first",["&:first-child"]),o("last",["&:last-child"]),o("only",["&:only-child"]),o("odd",["&:nth-child(odd)"]),o("even",["&:nth-child(even)"]),o("first-of-type",["&:first-of-type"]),o("last-of-type",["&:last-of-type"]),o("only-of-type",["&:only-of-type"]),o("visited",["&:visited"]),o("target",["&:target"]),o("open",["&:is([open], :popover-open, :open)"]),o("default",["&:default"]),o("checked",["&:checked"]),o("indeterminate",["&:indeterminate"]),o("placeholder-shown",["&:placeholder-shown"]),o("autofill",["&:autofill"]),o("optional",["&:optional"]),o("required",["&:required"]),o("valid",["&:valid"]),o("invalid",["&:invalid"]),o("user-valid",["&:user-valid"]),o("user-invalid",["&:user-invalid"]),o("in-range",["&:in-range"]),o("out-of-range",["&:out-of-range"]),o("read-only",["&:read-only"]),o("empty",["&:empty"]),o("focus-within",["&:focus-within"]),t.static("hover",d=>{d.nodes=[H("&:hover",[q("@media","(hover: hover)",d.nodes)])]}),o("focus",["&:focus"]),o("focus-visible",["&:focus-visible"]),o("active",["&:active"]),o("enabled",["&:enabled"]),o("disabled",["&:disabled"]),o("inert",["&:is([inert], [inert] *)"]),t.compound("in",2,(d,f)=>{if(f.modifier)return null;let p=!1;if(F([d],(h,b)=>{if(h.kind!=="rule")return R.Continue;for(let g of b.path())if(g.kind==="rule")return p=!1,R.Stop;h.selector=`:where(${h.selector.replaceAll("&","*")}) &`,p=!0}),!p)return null}),t.suggest("in",()=>Array.from(t.keys()).filter(d=>t.compoundsWith("in",d))),t.compound("has",2,(d,f)=>{if(f.modifier)return null;let p=!1;if(F([d],(h,b)=>{if(h.kind!=="rule")return R.Continue;for(let g of b.path())if(g.kind==="rule")return p=!1,R.Stop;h.selector=`&:has(${h.selector.replaceAll("&","*")})`,p=!0}),!p)return null}),t.suggest("has",()=>Array.from(t.keys()).filter(d=>t.compoundsWith("has",d))),t.functional("aria",(d,f)=>{if(!f.value||f.modifier)return null;f.value.kind==="arbitrary"?d.nodes=[H(`&[aria-${lo(f.value.value)}]`,d.nodes)]:d.nodes=[H(`&[aria-${f.value.value}="true"]`,d.nodes)]}),t.suggest("aria",()=>["busy","checked","disabled","expanded","hidden","pressed","readonly","required","selected"]),t.functional("data",(d,f)=>{if(!f.value||f.modifier)return null;d.nodes=[H(`&[data-${lo(f.value.value)}]`,d.nodes)]}),t.functional("nth",(d,f)=>{if(!f.value||f.modifier||f.value.kind==="named"&&!T(f.value.value))return null;d.nodes=[H(`&:nth-child(${f.value.value})`,d.nodes)]}),t.functional("nth-last",(d,f)=>{if(!f.value||f.modifier||f.value.kind==="named"&&!T(f.value.value))return null;d.nodes=[H(`&:nth-last-child(${f.value.value})`,d.nodes)]}),t.functional("nth-of-type",(d,f)=>{if(!f.value||f.modifier||f.value.kind==="named"&&!T(f.value.value))return null;d.nodes=[H(`&:nth-of-type(${f.value.value})`,d.nodes)]}),t.functional("nth-last-of-type",(d,f)=>{if(!f.value||f.modifier||f.value.kind==="named"&&!T(f.value.value))return null;d.nodes=[H(`&:nth-last-of-type(${f.value.value})`,d.nodes)]}),t.functional("supports",(d,f)=>{if(!f.value||f.modifier)return null;let p=f.value.value;if(p===null)return null;if(/^[\w-]*\s*\(/.test(p)){let h=p.replace(/\b(and|or|not)\b/g," $1 ");d.nodes=[q("@supports",h,d.nodes)];return}p.includes(":")||(p=`${p}: var(--tw)`),(p[0]!=="("||p[p.length-1]!==")")&&(p=`(${p})`),d.nodes=[q("@supports",p,d.nodes)]},{compounds:1}),o("motion-safe",["@media (prefers-reduced-motion: no-preference)"]),o("motion-reduce",["@media (prefers-reduced-motion: reduce)"]),o("contrast-more",["@media (prefers-contrast: more)"]),o("contrast-less",["@media (prefers-contrast: less)"]);{let d=function(f,p,h,b){if(f===p)return 0;let g=b.get(f);if(g===null)return h==="asc"?-1:1;let w=b.get(p);return w===null?h==="asc"?1:-1:yn(g,w,h)};var c=d;{let f=e.namespace("--breakpoint"),p=new W(h=>{switch(h.kind){case"static":return e.resolveValue(h.root,["--breakpoint"])??null;case"functional":{if(!h.value||h.modifier)return null;let b=null;return h.value.kind==="arbitrary"?b=h.value.value:h.value.kind==="named"&&(b=e.resolveValue(h.value.value,["--breakpoint"])),!b||b.includes("var(")?null:b}case"arbitrary":case"compound":return null}});t.group(()=>{t.functional("max",(h,b)=>{if(b.modifier)return null;let g=p.get(b);if(g===null)return null;h.nodes=[q("@media",`(width < ${g})`,h.nodes)]},{compounds:1})},(h,b)=>d(h,b,"desc",p)),t.suggest("max",()=>Array.from(f.keys()).filter(h=>h!==null)),t.group(()=>{for(let[h,b]of e.namespace("--breakpoint"))h!==null&&t.static(h,g=>{g.nodes=[q("@media",`(width >= ${b})`,g.nodes)]},{compounds:1});t.functional("min",(h,b)=>{if(b.modifier)return null;let g=p.get(b);if(g===null)return null;h.nodes=[q("@media",`(width >= ${g})`,h.nodes)]},{compounds:1})},(h,b)=>d(h,b,"asc",p)),t.suggest("min",()=>Array.from(f.keys()).filter(h=>h!==null))}{let f=e.namespace("--container"),p=new W(h=>{switch(h.kind){case"functional":{if(h.value===null)return null;let b=null;return h.value.kind==="arbitrary"?b=h.value.value:h.value.kind==="named"&&(b=e.resolveValue(h.value.value,["--container"])),!b||b.includes("var(")?null:b}case"static":case"arbitrary":case"compound":return null}});t.group(()=>{t.functional("@max",(h,b)=>{let g=p.get(b);if(g===null)return null;h.nodes=[q("@container",b.modifier?`${b.modifier.value} (width < ${g})`:`(width < ${g})`,h.nodes)]},{compounds:1})},(h,b)=>d(h,b,"desc",p)),t.suggest("@max",()=>Array.from(f.keys()).filter(h=>h!==null)),t.group(()=>{t.functional("@",(h,b)=>{let g=p.get(b);if(g===null)return null;h.nodes=[q("@container",b.modifier?`${b.modifier.value} (width >= ${g})`:`(width >= ${g})`,h.nodes)]},{compounds:1}),t.functional("@min",(h,b)=>{let g=p.get(b);if(g===null)return null;h.nodes=[q("@container",b.modifier?`${b.modifier.value} (width >= ${g})`:`(width >= ${g})`,h.nodes)]},{compounds:1})},(h,b)=>d(h,b,"asc",p)),t.suggest("@min",()=>Array.from(f.keys()).filter(h=>h!==null)),t.suggest("@",()=>Array.from(f.keys()).filter(h=>h!==null))}}return o("portrait",["@media (orientation: portrait)"]),o("landscape",["@media (orientation: landscape)"]),o("ltr",['&:where(:dir(ltr), [dir="ltr"], [dir="ltr"] *)']),o("rtl",['&:where(:dir(rtl), [dir="rtl"], [dir="rtl"] *)']),o("dark",["@media (prefers-color-scheme: dark)"]),o("starting",["@starting-style"]),o("print",["@media print"]),o("forced-colors",["@media (forced-colors: active)"]),o("inverted-colors",["@media (inverted-colors: inverted)"]),o("pointer-none",["@media (pointer: none)"]),o("pointer-coarse",["@media (pointer: coarse)"]),o("pointer-fine",["@media (pointer: fine)"]),o("any-pointer-none",["@media (any-pointer: none)"]),o("any-pointer-coarse",["@media (any-pointer: coarse)"]),o("any-pointer-fine",["@media (any-pointer: fine)"]),o("noscript",["@media (scripting: none)"]),t}function lo(e){if(e.includes("=")){let[t,...o]=L(e,"="),n=o.join("=").trim();if(n[0]==="'"||n[0]==='"')return e;if(n.length>1){let r=n[n.length-1];if(n[n.length-2]===" "&&(r==="i"||r==="I"||r==="s"||r==="S"))return`${t}="${n.slice(0,-2)}" ${r}`}return`${t}="${n}"`}return e}function No(e,t){F(e,o=>{if(o.kind==="at-rule"&&o.name==="@slot")return R.Replace(t);if(o.kind==="at-rule"&&(o.name==="@keyframes"||o.name==="@property"))return Object.assign(o,B([q(o.name,o.params,o.nodes)])),R.Skip})}function ot(e,t){let o=0;return F(e,n=>{if(n.kind!=="at-rule"||n.name!=="@variant")return;let r=H("&",n.nodes),s=n.params,i=t.parseVariant(s);if(i===null)throw new Error(`Cannot use \`@variant\` with unknown variant: ${s}`);if(Vn(r,i,t.variants)===null)throw new Error(`Cannot use \`@variant\` with variant: ${s}`);return o|=32,R.Replace(r)}),o}function vl(e){let t=Zr(e),o=bl(e),n=new W(c=>Wr(c,u)),r=new W(c=>Array.from(_r(c,u))),s=new W(c=>new W(d=>{let f=wl(d,u,c);try{nt(f.map(({node:p})=>p),u),ot(f.map(({node:p})=>p),u)}catch{return[]}return f})),i=new W(c=>{for(let d of xo(c))e.markUsedVariable(d)}),u={theme:e,utilities:t,variants:o,invalidCandidates:new Set,important:!1,candidatesToCss(c){let d=[];for(let f of c){let p=!1,{astNodes:h}=En([f],this,{onInvalidCandidate(){p=!0}});h=Le(h,u,0),h.length===0||p?d.push(null):d.push(pe(h))}return d},getClassOrder(c){return gl(this,c)},getClassList(){return pl(this)},getVariants(){return ml(this)},parseCandidate(c){return r.get(c)},parseVariant(c){return n.get(c)},compileAstNodes(c,d=1){return s.get(d).get(c)},printCandidate(c){return Lr(u,c)},printVariant(c){return Qn(c)},getVariantOrder(){let c=Array.from(n.values());c.sort((h,b)=>this.variants.compare(h,b));let d=new Map,f,p=0;for(let h of c)h!==null&&(f!==void 0&&this.variants.compare(f,h)!==0&&p++,d.set(h,p),f=h);return d},resolveThemeValue(c,d=!0){let f=c.lastIndexOf("/"),p=null;f!==-1&&(p=c.slice(f+1).trim(),c=c.slice(0,f).trim());let h=e.resolve(null,[c],d?1:0)??void 0;return p&&h?ee(h,p):h},trackUsedVariables(c){i.get(c)},canonicalizeCandidates(c,d){return Ti(this,c,d)},storage:{}};return u}var ao=["container-type","pointer-events","visibility","position","inset","inset-inline","inset-block","inset-inline-start","inset-inline-end","top","right","bottom","left","isolation","z-index","order","grid-column","grid-column-start","grid-column-end","grid-row","grid-row-start","grid-row-end","float","clear","--tw-container-component","margin","margin-inline","margin-block","margin-inline-start","margin-inline-end","margin-top","margin-right","margin-bottom","margin-left","box-sizing","display","field-sizing","aspect-ratio","height","max-height","min-height","width","max-width","min-width","flex","flex-shrink","flex-grow","flex-basis","table-layout","caption-side","border-collapse","border-spacing","transform-origin","translate","--tw-translate-x","--tw-translate-y","--tw-translate-z","scale","--tw-scale-x","--tw-scale-y","--tw-scale-z","rotate","--tw-rotate-x","--tw-rotate-y","--tw-rotate-z","--tw-skew-x","--tw-skew-y","transform","animation","cursor","touch-action","--tw-pan-x","--tw-pan-y","--tw-pinch-zoom","resize","scroll-snap-type","--tw-scroll-snap-strictness","scroll-snap-align","scroll-snap-stop","scroll-margin","scroll-margin-inline","scroll-margin-block","scroll-margin-inline-start","scroll-margin-inline-end","scroll-margin-top","scroll-margin-right","scroll-margin-bottom","scroll-margin-left","scroll-padding","scroll-padding-inline","scroll-padding-block","scroll-padding-inline-start","scroll-padding-inline-end","scroll-padding-top","scroll-padding-right","scroll-padding-bottom","scroll-padding-left","list-style-position","list-style-type","list-style-image","appearance","columns","break-before","break-inside","break-after","grid-auto-columns","grid-auto-flow","grid-auto-rows","grid-template-columns","grid-template-rows","flex-direction","flex-wrap","place-content","place-items","align-content","align-items","justify-content","justify-items","gap","column-gap","row-gap","--tw-space-x-reverse","--tw-space-y-reverse","divide-x-width","divide-y-width","--tw-divide-y-reverse","divide-style","divide-color","place-self","align-self","justify-self","overflow","overflow-x","overflow-y","overscroll-behavior","overscroll-behavior-x","overscroll-behavior-y","scroll-behavior","border-radius","border-start-radius","border-end-radius","border-top-radius","border-right-radius","border-bottom-radius","border-left-radius","border-start-start-radius","border-start-end-radius","border-end-end-radius","border-end-start-radius","border-top-left-radius","border-top-right-radius","border-bottom-right-radius","border-bottom-left-radius","border-width","border-inline-width","border-block-width","border-inline-start-width","border-inline-end-width","border-top-width","border-right-width","border-bottom-width","border-left-width","border-style","border-inline-style","border-block-style","border-inline-start-style","border-inline-end-style","border-top-style","border-right-style","border-bottom-style","border-left-style","border-color","border-inline-color","border-block-color","border-inline-start-color","border-inline-end-color","border-top-color","border-right-color","border-bottom-color","border-left-color","background-color","background-image","--tw-gradient-position","--tw-gradient-stops","--tw-gradient-via-stops","--tw-gradient-from","--tw-gradient-from-position","--tw-gradient-via","--tw-gradient-via-position","--tw-gradient-to","--tw-gradient-to-position","mask-image","--tw-mask-top","--tw-mask-top-from-color","--tw-mask-top-from-position","--tw-mask-top-to-color","--tw-mask-top-to-position","--tw-mask-right","--tw-mask-right-from-color","--tw-mask-right-from-position","--tw-mask-right-to-color","--tw-mask-right-to-position","--tw-mask-bottom","--tw-mask-bottom-from-color","--tw-mask-bottom-from-position","--tw-mask-bottom-to-color","--tw-mask-bottom-to-position","--tw-mask-left","--tw-mask-left-from-color","--tw-mask-left-from-position","--tw-mask-left-to-color","--tw-mask-left-to-position","--tw-mask-linear","--tw-mask-linear-position","--tw-mask-linear-from-color","--tw-mask-linear-from-position","--tw-mask-linear-to-color","--tw-mask-linear-to-position","--tw-mask-radial","--tw-mask-radial-shape","--tw-mask-radial-size","--tw-mask-radial-position","--tw-mask-radial-from-color","--tw-mask-radial-from-position","--tw-mask-radial-to-color","--tw-mask-radial-to-position","--tw-mask-conic","--tw-mask-conic-position","--tw-mask-conic-from-color","--tw-mask-conic-from-position","--tw-mask-conic-to-color","--tw-mask-conic-to-position","box-decoration-break","background-size","background-attachment","background-clip","background-position","background-repeat","background-origin","mask-composite","mask-mode","mask-type","mask-size","mask-clip","mask-position","mask-repeat","mask-origin","fill","stroke","stroke-width","object-fit","object-position","padding","padding-inline","padding-block","padding-inline-start","padding-inline-end","padding-top","padding-right","padding-bottom","padding-left","text-align","text-indent","vertical-align","font-family","font-size","line-height","font-weight","letter-spacing","text-wrap","overflow-wrap","word-break","text-overflow","hyphens","white-space","color","text-transform","font-style","font-stretch","font-variant-numeric","text-decoration-line","text-decoration-color","text-decoration-style","text-decoration-thickness","text-underline-offset","-webkit-font-smoothing","placeholder-color","caret-color","accent-color","color-scheme","opacity","background-blend-mode","mix-blend-mode","box-shadow","--tw-shadow","--tw-shadow-color","--tw-ring-shadow","--tw-ring-color","--tw-inset-shadow","--tw-inset-shadow-color","--tw-inset-ring-shadow","--tw-inset-ring-color","--tw-ring-offset-width","--tw-ring-offset-color","outline","outline-width","outline-offset","outline-color","--tw-blur","--tw-brightness","--tw-contrast","--tw-drop-shadow","--tw-grayscale","--tw-hue-rotate","--tw-invert","--tw-saturate","--tw-sepia","filter","--tw-backdrop-blur","--tw-backdrop-brightness","--tw-backdrop-contrast","--tw-backdrop-grayscale","--tw-backdrop-hue-rotate","--tw-backdrop-invert","--tw-backdrop-opacity","--tw-backdrop-saturate","--tw-backdrop-sepia","backdrop-filter","transition-property","transition-behavior","transition-delay","transition-duration","transition-timing-function","will-change","contain","content","forced-color-adjust"];function En(e,t,{onInvalidCandidate:o,respectImportant:n}={}){let r=new Map,s=[],i=new Map;for(let d of e){if(t.invalidCandidates.has(d)){o?.(d);continue}let f=t.parseCandidate(d);if(f.length===0){o?.(d);continue}i.set(d,f)}let u=0;(n??!0)&&(u|=1);let c=t.getVariantOrder();for(let[d,f]of i){let p=!1;for(let h of f){let b=t.compileAstNodes(h,u);if(b.length!==0){p=!0;for(let{node:g,propertySort:w}of b){let $=0n;for(let A of h.variants)$|=1n<<BigInt(c.get(A));r.set(g,{properties:w,variants:$,candidate:d}),s.push(g)}}}p||o?.(d)}return s.sort((d,f)=>{let p=r.get(d),h=r.get(f);if(p.variants-h.variants!==0n)return Number(p.variants-h.variants);let b=0;for(;b<p.properties.order.length&&b<h.properties.order.length&&p.properties.order[b]===h.properties.order[b];)b+=1;return(p.properties.order[b]??1/0)-(h.properties.order[b]??1/0)||h.properties.count-p.properties.count||Co(p.candidate,h.candidate)}),{astNodes:s,nodeSorting:r}}function wl(e,t,o){let n=xl(e,t);if(n.length===0)return[];let r=t.important&&!!(o&1),s=[],i=`.${Cn(e.raw)}`;for(let u of n){let c=yl(u);(e.important||r)&&Oo(u);let d={kind:"rule",selector:i,nodes:u};for(let f of e.variants)if(Vn(d,f,t.variants)===null)return[];s.push({node:d,propertySort:c})}return s}function Vn(e,t,o,n=0){if(t.kind==="arbitrary"){if(t.relative&&n===0)return null;e.nodes=[J(t.selector,e.nodes)];return}let{applyFn:r}=o.get(t.root);if(t.kind==="compound"){let s=q("@slot");if(Vn(s,t.variant,o,n+1)===null||t.root==="not"&&s.nodes.length>1)return null;for(let i of s.nodes)if(i.kind!=="rule"&&i.kind!=="at-rule"||r(i,t)===null)return null;F(s.nodes,i=>{if((i.kind==="rule"||i.kind==="at-rule")&&i.nodes.length<=0)return i.nodes=e.nodes,R.Skip}),e.nodes=s.nodes;return}if(r(e,t)===null)return null}function so(e){let t=e.options?.types??[];return t.length>1&&t.includes("any")}function xl(e,t){if(e.kind==="arbitrary"){let i=e.value;return e.modifier&&(i=Z(i,e.modifier,t.theme)),i===null?[]:[[l(e.property,i)]]}let o=t.utilities.get(e.root)??[],n=[],r=o.filter(i=>!so(i));for(let i of r){if(i.kind!==e.kind)continue;let u=i.compileFn(e);if(u!==void 0){if(u===null)return n;n.push(u)}}if(n.length>0)return n;let s=o.filter(i=>so(i));for(let i of s){if(i.kind!==e.kind)continue;let u=i.compileFn(e);if(u!==void 0){if(u===null)return n;n.push(u)}}return n}function Oo(e){for(let t of e)t.kind!=="at-root"&&(t.kind==="declaration"?t.important=!0:(t.kind==="rule"||t.kind==="at-rule")&&Oo(t.nodes))}function yl(e){let t=new Set,o=0,n=e.slice(),r=!1;for(;n.length>0;){let s=n.shift();if(s.kind==="declaration"){if(s.value===void 0||(o++,r))continue;if(s.property==="--tw-sort"){let u=ao.indexOf(s.value??"");if(u!==-1){t.add(u),r=!0;continue}}let i=ao.indexOf(s.property);i!==-1&&t.add(i)}else if(s.kind==="rule"||s.kind==="at-rule")for(let i of s.nodes)n.push(i)}return{order:Array.from(t).sort((s,i)=>s-i),count:o}}function Xe(e,t){let o=0,n=J("&",e),r=new Set,s=new W(()=>new Set),i=new W(()=>new Set);F([n],(p,h)=>{if(p.kind==="at-rule"){if(p.name==="@keyframes")return F(p.nodes,b=>{if(b.kind==="at-rule"&&b.name==="@apply")throw new Error("You cannot use `@apply` inside `@keyframes`.")}),R.Skip;if(p.name==="@utility"){let b=p.params.replace(/-\*$/,"");i.get(b).add(p),F(p.nodes,g=>{if(!(g.kind!=="at-rule"||g.name!=="@apply")){r.add(p);for(let w of co(g,t))s.get(p).add(w)}});return}if(p.name==="@apply"){if(h.parent===null)return;o|=1,r.add(h.parent);for(let b of co(p,t))for(let g of h.path())r.has(g)&&s.get(g).add(b)}}});let u=new Set,c=[],d=new Set;function f(p,h=[]){if(!u.has(p)){if(d.has(p)){let b=h[(h.indexOf(p)+1)%h.length];throw p.kind==="at-rule"&&p.name==="@utility"&&b.kind==="at-rule"&&b.name==="@utility"&&F(p.nodes,g=>{if(g.kind!=="at-rule"||g.name!=="@apply")return;let w=g.params.split(/\s+/g);for(let $ of w)for(let A of t.parseCandidate($))switch(A.kind){case"arbitrary":break;case"static":case"functional":if(b.params.replace(/-\*$/,"")===A.root)throw new Error(`You cannot \`@apply\` the \`${$}\` utility here because it creates a circular dependency.`);break;default:}}),new Error(`Circular dependency detected:

${pe([p])}
Relies on:

${pe([b])}`)}d.add(p);for(let b of s.get(p))for(let g of i.get(b))h.push(p),f(g,h),h.pop();u.add(p),d.delete(p),c.push(p)}}for(let p of r)f(p);for(let p of c)"nodes"in p&&F(p.nodes,h=>{if(h.kind!=="at-rule"||h.name!=="@apply")return;let b=h.params.split(/(\s+)/g),g={},w=0;for(let[$,A]of b.entries())$%2===0&&(g[A]=w),w+=A.length;{let $=Object.keys(g),A=En($,t,{respectImportant:!1,onInvalidCandidate:E=>{if(t.theme.prefix&&!E.startsWith(t.theme.prefix))throw new Error(`Cannot apply unprefixed utility class \`${E}\`. Did you mean \`${t.theme.prefix}:${E}\`?`);if(t.invalidCandidates.has(E))throw new Error(`Cannot apply utility class \`${E}\` because it has been explicitly disabled: https://tailwindcss.com/docs/detecting-classes-in-source-files#explicitly-excluding-classes`);let N=L(E,":");if(N.length>1){let _=N.pop();if(t.candidatesToCss([_])[0]){let O=t.candidatesToCss(N.map(D=>`${D}:[--tw-variant-check:1]`)),M=N.filter((D,P)=>O[P]===null);if(M.length>0){if(M.length===1)throw new Error(`Cannot apply utility class \`${E}\` because the ${M.map(D=>`\`${D}\``)} variant does not exist.`);{let D=new Intl.ListFormat("en",{style:"long",type:"conjunction"});throw new Error(`Cannot apply utility class \`${E}\` because the ${D.format(M.map(P=>`\`${P}\``))} variants do not exist.`)}}}}throw t.theme.size===0?new Error(`Cannot apply unknown utility class \`${E}\`. Are you using CSS modules or similar and missing \`@reference\`? https://tailwindcss.com/docs/functions-and-directives#reference-directive`):new Error(`Cannot apply unknown utility class \`${E}\``)}}),y=h.src,x=A.astNodes.map(E=>{let N=A.nodeSorting.get(E)?.candidate,_=N?g[N]:void 0;if(E=oe(E),!y||!N||_===void 0)return F([E],M=>{M.src=y}),E;let O=[y[0],y[1],y[2]];return O[1]+=7+_,O[2]=O[1]+N.length,F([E],M=>{M.src=O}),E}),U=[];for(let E of x)if(E.kind==="rule")for(let N of E.nodes)U.push(N);else U.push(E);return R.Replace(U)}});return o}function*co(e,t){for(let o of e.params.split(/\s+/g))for(let n of t.parseCandidate(o))switch(n.kind){case"arbitrary":break;case"static":case"functional":yield n.root;break;default:}}async function Ko(e,t,o,n=0,r=!1){let s=0,i=[];return F(e,u=>{if(u.kind==="at-rule"&&(u.name==="@import"||u.name==="@reference")){let c=$l(Y(u.params));if(c===null)return;u.name==="@reference"&&(c.media="reference"),s|=2;let{uri:d,layer:f,media:p,supports:h}=c;if(d.startsWith("data:")||d.startsWith("http://")||d.startsWith("https://"))return;let b=Ce({},[]);return i.push((async()=>{if(n>100)throw new Error(`Exceeded maximum recursion depth while resolving \`${d}\` in \`${t}\`)`);let g=await o(d,t),w=Zn(g.content,{from:r?g.path:void 0});await Ko(w,g.base,o,n+1,r),b.nodes=zl(u,[Ce({base:g.base},w)],f,p,h)})()),R.ReplaceSkip(b)}}),i.length>0&&await Promise.all(i),s}function $l(e){let t,o=null,n=null,r=null;for(let s=0;s<e.length;s++){let i=e[s];if(i.kind!=="separator"){if(i.kind==="word"&&!t){if(!i.value||i.value[0]!=='"'&&i.value[0]!=="'")return null;t=i.value.slice(1,-1);continue}if(i.kind==="function"&&i.value.toLowerCase()==="url"||!t)return null;if((i.kind==="word"||i.kind==="function")&&i.value.toLowerCase()==="layer"){if(o)return null;if(r)throw new Error("`layer(\u2026)` in an `@import` should come before any other functions or conditions");"nodes"in i?o=G(i.nodes):o="";continue}if(i.kind==="function"&&i.value.toLowerCase()==="supports"){if(r)return null;r=G(i.nodes);continue}n=G(e.slice(s));break}}return t?{uri:t,layer:o,media:n,supports:r}:null}function zl(e,t,o,n,r){let s=t;if(o!==null){let i=q("@layer",o,s);i.src=e.src,s=[i]}if(n!==null){let i=q("@media",n,s);i.src=e.src,s=[i]}if(r!==null){let i=q("@supports",r[0]==="("?r:`(${r})`,s);i.src=e.src,s=[i]}return s}function qe(e){if(Object.prototype.toString.call(e)!=="[object Object]")return!1;let t=Object.getPrototypeOf(e);return t===null||Object.getPrototypeOf(t)===null}function rt(e,t,o,n=[]){for(let r of t)if(r!=null)for(let s of Reflect.ownKeys(r)){n.push(s);let i=o(e[s],r[s],n);i!==void 0?e[s]=i:!qe(e[s])||!qe(r[s])?e[s]=r[s]:e[s]=rt({},[e[s],r[s]],o,n),n.pop()}return e}function Uo(e,t,o){return function(n,r){let s=n.lastIndexOf("/"),i=null;s!==-1&&(i=n.slice(s+1).trim(),n=n.slice(0,s).trim());let u=(()=>{let c=An(n),[d,f]=Sl(e.theme,c),p=o(uo(t()??{},c)??null);if(typeof p=="string"&&(p=p.replace("<alpha-value>","1")),typeof d!="object")return typeof f!="object"&&f&4?p??d:d;if(p!==null&&typeof p=="object"&&!Array.isArray(p)){let h=rt({},[p],(b,g)=>g);if(d===null&&Object.hasOwn(p,"__CSS_VALUES__")){let b={};for(let g in p.__CSS_VALUES__)b[g]=p[g],delete h[g];d=b}for(let b in d)b!=="__CSS_VALUES__"&&(p?.__CSS_VALUES__?.[b]&4&&uo(h,b.split("-"))!==void 0||(h[wn(b)]=d[b]));return h}if(Array.isArray(d)&&Array.isArray(f)&&Array.isArray(p)){let h=d[0],b=d[1];f[0]&4&&(h=p[0]??h);for(let g of Object.keys(b))f[1][g]&4&&(b[g]=p[1][g]??b[g]);return[h,b]}return d??p})();return i&&typeof u=="string"&&(u=ee(u,i)),u??r}}function Sl(e,t){if(t.length===1&&t[0].startsWith("--"))return[e.get([t[0]]),e.getOptions(t[0])];let o=Sn(t),n=new Map,r=new W(()=>new Map),s=e.namespace(`--${o}`);if(s.size===0)return[null,0];let i=new Map;for(let[f,p]of s){if(!f||!f.includes("--")){n.set(f,p),i.set(f,e.getOptions(f?`--${o}-${f}`:`--${o}`));continue}let h=f.indexOf("--"),b=f.slice(0,h),g=f.slice(h+2);g=g.replace(/-([a-z])/g,(w,$)=>$.toUpperCase()),r.get(b===""?null:b).set(g,[p,e.getOptions(`--${o}${f}`)])}let u=e.getOptions(`--${o}`);for(let[f,p]of r){let h=n.get(f);if(typeof h!="string")continue;let b={},g={};for(let[w,[$,A]]of p)b[w]=$,g[w]=A;n.set(f,[h,b]),i.set(f,[u,g])}let c={},d={};for(let[f,p]of n)ho(c,[f??"DEFAULT"],p);for(let[f,p]of i)ho(d,[f??"DEFAULT"],p);return t[t.length-1]==="DEFAULT"?[c?.DEFAULT??null,d.DEFAULT??0]:"DEFAULT"in c&&Object.keys(c).length===1?[c.DEFAULT,d.DEFAULT??0]:(c.__CSS_VALUES__=d,[c,d])}function uo(e,t){for(let o=0;o<t.length;++o){let n=t[o];if(e?.[n]===void 0){if(t[o+1]===void 0)return;t[o+1]=`${n}-${t[o+1]}`;continue}if(typeof e=="string")return;e=e[n]}return e}function ho(e,t,o){for(let n of t.slice(0,-1))e[n]===void 0&&(e[n]={}),e=e[n];e[t[t.length-1]]=o}var po=/^[a-z@][a-zA-Z0-9/%._-]*$/;function fo({designSystem:e,ast:t,resolvedConfig:o,featuresRef:n,referenceMode:r,src:s}){let i={addBase(u){if(r)return;let c=ve(u);n.current|=nt(c,e);let d=q("@layer","base",c);F([d],f=>{f.src=s}),t.push(d)},addVariant(u,c){if(!Ro.test(u))throw new Error(`\`addVariant('${u}')\` defines an invalid variant name. Variants should only contain alphanumeric, dashes, or underscore characters and start with a lowercase letter or number.`);if(typeof c=="string"){if(c.includes(":merge("))return}else if(Array.isArray(c)){if(c.some(f=>f.includes(":merge(")))return}else if(typeof c=="object"){let f=function(p,h){return Object.entries(p).some(([b,g])=>b.includes(h)||typeof g=="object"&&f(g,h))};var d=f;if(f(c,":merge("))return}typeof c=="string"||Array.isArray(c)?e.variants.static(u,f=>{f.nodes=mo(c,f.nodes)},{compounds:Ge(typeof c=="string"?[c]:c)}):typeof c=="object"&&e.variants.fromAst(u,ve(c),e)},matchVariant(u,c,d){function f(h,b,g){let w=c(h,{modifier:b?.value??null});return mo(w,g)}try{let h=c("a",{modifier:null});if(typeof h=="string"&&h.includes(":merge(")||Array.isArray(h)&&h.some(b=>b.includes(":merge(")))return}catch{}let p=Object.keys(d?.values??{});e.variants.group(()=>{e.variants.functional(u,(h,b)=>{if(!b.value){if(d?.values&&"DEFAULT"in d.values){h.nodes=f(d.values.DEFAULT,b.modifier,h.nodes);return}return null}if(b.value.kind==="arbitrary")h.nodes=f(b.value.value,b.modifier,h.nodes);else if(b.value.kind==="named"&&d?.values){let g=d.values[b.value.value];if(typeof g!="string")return null;h.nodes=f(g,b.modifier,h.nodes)}else return null})},(h,b)=>{if(h.kind!=="functional"||b.kind!=="functional")return 0;let g=h.value?h.value.value:"DEFAULT",w=b.value?b.value.value:"DEFAULT",$=d?.values?.[g]??g,A=d?.values?.[w]??w;if(d&&typeof d.sort=="function")return d.sort({value:$,modifier:h.modifier?.value??null},{value:A,modifier:b.modifier?.value??null});let y=p.indexOf(g),x=p.indexOf(w);return y=y===-1?p.length:y,x=x===-1?p.length:x,y!==x?y-x:$<A?-1:1}),e.variants.suggest(u,()=>Object.keys(d?.values??{}).filter(h=>h!=="DEFAULT"))},addUtilities(u){u=Array.isArray(u)?u:[u];let c=u.flatMap(f=>Object.entries(f));c=c.flatMap(([f,p])=>L(f,",").map(h=>[h.trim(),p]));let d=new W(()=>[]);for(let[f,p]of c){if(f.startsWith("@keyframes ")){if(!r){let g=J(f,ve(p));F([g],w=>{w.src=s}),t.push(g)}continue}let h=Ye(f),b=!1;if(F(h,g=>{if(g.kind==="selector"&&g.value[0]==="."&&po.test(g.value.slice(1))){let w=g.value;g.value="&";let $=$e(h),A=w.slice(1),y=$==="&"?ve(p):[J($,ve(p))];d.get(A).push(...y),b=!0,g.value=w;return}if(g.kind==="function"&&g.value===":not")return R.Skip}),!b)throw new Error(`\`addUtilities({ '${f}' : \u2026 })\` defines an invalid utility selector. Utilities must be a single class name and start with a lowercase letter, eg. \`.scrollbar-none\`.`)}for(let[f,p]of d)e.theme.prefix&&F(p,h=>{if(h.kind==="rule"){let b=Ye(h.selector);F(b,g=>{g.kind==="selector"&&g.value[0]==="."&&(g.value=`.${e.theme.prefix}\\:${g.value.slice(1)}`)}),h.selector=$e(b)}}),e.utilities.static(f,h=>{let b=p.map(oe);return go(b,f,h.raw),n.current|=Xe(b,e),b})},matchUtilities(u,c){let d=c?.type?Array.isArray(c?.type)?c.type:[c.type]:["any"];for(let[p,h]of Object.entries(u)){let b=function({negative:g}){return w=>{if(w.value?.kind==="arbitrary"&&d.length>0&&!d.includes("any")&&(w.value.dataType&&!d.includes(w.value.dataType)||!w.value.dataType&&!X(w.value.value,d)))return;let $=d.includes("color"),A=null,y=!1;{let E=c?.values??{};$&&(E=Object.assign({inherit:"inherit",transparent:"transparent",current:"currentcolor"},E)),w.value?w.value.kind==="arbitrary"?A=w.value.value:w.value.fraction&&E[w.value.fraction]?(A=E[w.value.fraction],y=!0):E[w.value.value]?A=E[w.value.value]:E.__BARE_VALUE__&&(A=E.__BARE_VALUE__(w.value)??null,y=(w.value.fraction!==null&&A?.includes("/"))??!1):A=E.DEFAULT??null}if(A===null)return;let x;{let E=c?.modifiers??null;w.modifier?E==="any"||w.modifier.kind==="arbitrary"?x=w.modifier.value:E?.[w.modifier.value]?x=E[w.modifier.value]:$&&!Number.isNaN(Number(w.modifier.value))?x=`${w.modifier.value}%`:x=null:x=null}if(w.modifier&&x===null&&!y)return w.value?.kind==="arbitrary"?null:void 0;$&&x!==null&&(A=ee(A,x)),g&&(A=`calc(${A} * -1)`);let U=ve(h(A,{modifier:x}));return go(U,p,w.raw),n.current|=Xe(U,e),U}};var f=b;if(!po.test(p))throw new Error(`\`matchUtilities({ '${p}' : \u2026 })\` defines an invalid utility name. Utilities should be alphanumeric and start with a lowercase letter, eg. \`scrollbar\`.`);c?.supportsNegativeValues&&e.utilities.functional(`-${p}`,b({negative:!0}),{types:d}),e.utilities.functional(p,b({negative:!1}),{types:d}),e.utilities.suggest(p,()=>{let g=c?.values??{},w=new Set(Object.keys(g));w.delete("__BARE_VALUE__"),w.delete("__CSS_VALUES__"),w.has("DEFAULT")&&(w.delete("DEFAULT"),w.add(null));let $=c?.modifiers??{},A=$==="any"?[]:Object.keys($);return[{supportsNegative:c?.supportsNegativeValues??!1,values:Array.from(w),modifiers:A}]})}},addComponents(u,c){this.addUtilities(u,c)},matchComponents(u,c){this.matchUtilities(u,c)},theme:Uo(e,()=>o.theme??{},u=>u),prefix(u){return u},config(u,c){let d=o;if(!u)return d;let f=An(u);for(let p=0;p<f.length;++p){let h=f[p];if(d[h]===void 0)return c;d=d[h]}return d??c}};return i.addComponents=i.addComponents.bind(i),i.matchComponents=i.matchComponents.bind(i),i}function ve(e){let t=[];e=Array.isArray(e)?e:[e];let o=e.flatMap(n=>Object.entries(n));for(let[n,r]of o)if(r!=null&&r!==!1)if(typeof r!="object"){if(!n.startsWith("--")){if(r==="@slot"){t.push(J(n,[q("@slot")]));continue}n=n.replace(/([A-Z])/g,"-$1").toLowerCase()}t.push(l(n,String(r)))}else if(Array.isArray(r))for(let s of r)typeof s=="string"?t.push(l(n,s)):t.push(J(n,ve(s)));else t.push(J(n,ve(r)));return t}function mo(e,t){return(typeof e=="string"?[e]:e).flatMap(o=>{if(o.trim().endsWith("}")){let n=o.replace("}","{@slot}}"),r=Zn(n);return No(r,t),r}else return J(o,t)})}function go(e,t,o){F(e,n=>{if(n.kind==="rule"){let r=Ye(n.selector);F(r,s=>{s.kind==="selector"&&s.value===`.${t}`&&(s.value=`.${Cn(o)}`)}),n.selector=$e(r)}})}function Al(e,t){for(let o of Cl(t))e.theme.addKeyframes(o)}function Cl(e){let t=[];if("keyframes"in e.theme)for(let[o,n]of Object.entries(e.theme.keyframes))t.push(q("@keyframes",o,ve(n)));return t}function jl(e){return{theme:{...kt,colors:({theme:t})=>t("color",{}),extend:{fontSize:({theme:t})=>({...t("text",{})}),boxShadow:({theme:t})=>({...t("shadow",{})}),animation:({theme:t})=>({...t("animate",{})}),aspectRatio:({theme:t})=>({...t("aspect",{})}),borderRadius:({theme:t})=>({...t("radius",{})}),screens:({theme:t})=>({...t("breakpoint",{})}),letterSpacing:({theme:t})=>({...t("tracking",{})}),lineHeight:({theme:t})=>({...t("leading",{})}),transitionDuration:{DEFAULT:e.get(["--default-transition-duration"])??null},transitionTimingFunction:{DEFAULT:e.get(["--default-transition-timing-function"])??null},maxWidth:({theme:t})=>({...t("container",{})})}}}}var El={blocklist:[],future:{},prefix:"",important:!1,darkMode:null,theme:{},plugins:[],content:{files:[]}};function ko(e,t){let o={design:e,configs:[],plugins:[],content:{files:[]},theme:{},extend:{},result:structuredClone(El)};for(let r of t)Gn(o,r);for(let r of o.configs)"darkMode"in r&&r.darkMode!==void 0&&(o.result.darkMode=r.darkMode??null),"prefix"in r&&r.prefix!==void 0&&(o.result.prefix=r.prefix??""),"blocklist"in r&&r.blocklist!==void 0&&(o.result.blocklist=r.blocklist??[]),"important"in r&&r.important!==void 0&&(o.result.important=r.important??!1);let n=Tl(o);return{resolvedConfig:{...o.result,content:o.content,theme:o.theme,plugins:o.plugins},replacedThemeKeys:n}}function Vl(e,t){if(Array.isArray(e)&&qe(e[0]))return e.concat(t);if(Array.isArray(t)&&qe(t[0])&&qe(e))return[e,...t];if(Array.isArray(t))return t}function Gn(e,{config:t,base:o,path:n,reference:r,src:s}){let i=[];for(let d of t.plugins??[])"__isOptionsFunction"in d?i.push({...d(),reference:r,src:s}):"handler"in d?i.push({...d,reference:r,src:s}):i.push({handler:d,reference:r,src:s});if(Array.isArray(t.presets)&&t.presets.length===0)throw new Error("Error in the config file/plugin/preset. An empty preset (`preset: []`) is not currently supported.");for(let d of t.presets??[])Gn(e,{path:n,base:o,config:d,reference:r,src:s});for(let d of i)e.plugins.push(d),d.config&&Gn(e,{path:n,base:o,config:d.config,reference:!!d.reference,src:d.src??s});let u=t.content??[],c=Array.isArray(u)?u:u.files;for(let d of c)e.content.files.push(typeof d=="object"?d:{base:o,pattern:d});e.configs.push(t)}function Tl(e){var s;let t=new Set,o=Uo(e.design,()=>e.theme,r),n=Object.assign(o,{theme:o,colors:Ze});function r(i){return typeof i=="function"?i(n)??null:i??null}for(let i of e.configs){let u=i.theme??{},c=u.extend??{};for(let d in u)d!=="extend"&&t.add(d);Object.assign(e.theme,u);for(let d in c)(s=e.extend)[d]??(s[d]=[]),e.extend[d].push(c[d])}delete e.theme.extend;for(let i in e.extend){let u=[e.theme[i],...e.extend[i]];e.theme[i]=()=>{let c=u.map(r);return rt({},c,Vl)}}for(let i in e.theme)e.theme[i]=r(e.theme[i]);if(e.theme.screens&&typeof e.theme.screens=="object")for(let i of Object.keys(e.theme.screens)){let u=e.theme.screens[i];u&&typeof u=="object"&&("raw"in u||"max"in u||"min"in u&&(e.theme.screens[i]=u.min))}return t}function Rl(e,t){let o=e.theme.container||{};if(typeof o!="object"||o===null)return;let n=Nl(o,t);n.length!==0&&t.utilities.static("container",()=>n.map(oe))}function Nl({center:e,padding:t,screens:o},n){let r=[],s=null;if(e&&r.push(l("margin-inline","auto")),(typeof t=="string"||typeof t=="object"&&t!==null&&"DEFAULT"in t)&&r.push(l("padding-inline",typeof t=="string"?t:t.DEFAULT)),typeof o=="object"&&o!==null){s=new Map;let i=Array.from(n.theme.namespace("--breakpoint").entries());if(i.sort((u,c)=>yn(u[1],c[1],"asc")),i.length>0){let[u]=i[0];r.push(q("@media",`(width >= --theme(--breakpoint-${u}))`,[l("max-width","none")]))}for(let[u,c]of Object.entries(o)){if(typeof c=="object")if("min"in c)c=c.min;else continue;s.set(u,q("@media",`(width >= ${c})`,[l("max-width",c)]))}}if(typeof t=="object"&&t!==null){let i=Object.entries(t).filter(([u])=>u!=="DEFAULT").map(([u,c])=>[u,n.theme.resolveValue(u,["--breakpoint"]),c]).filter(Boolean);i.sort((u,c)=>yn(u[1],c[1],"asc"));for(let[u,,c]of i)if(s&&s.has(u))s.get(u).nodes.push(l("padding-inline",c));else{if(s)continue;r.push(q("@media",`(width >= theme(--breakpoint-${u}))`,[l("padding-inline",c)]))}}if(s)for(let[,i]of s)r.push(i);return r}function Ol({addVariant:e,config:t}){let o=t("darkMode",null),[n,r=".dark"]=Array.isArray(o)?o:[o];if(n==="variant"){let s;if(Array.isArray(r)||typeof r=="function"?s=r:typeof r=="string"&&(s=[r]),Array.isArray(s))for(let i of s)i===".dark"?(n=!1,console.warn('When using `variant` for `darkMode`, you must provide a selector.\nExample: `darkMode: ["variant", ".your-selector &"]`')):i.includes("&")||(n=!1,console.warn('When using `variant` for `darkMode`, your selector must contain `&`.\nExample `darkMode: ["variant", ".your-selector &"]`'));r=s}n===null||(n==="selector"?e("dark",`&:where(${r}, ${r} *)`):n==="media"?e("dark","@media (prefers-color-scheme: dark)"):n==="variant"?e("dark",r):n==="class"&&e("dark",`&:is(${r} *)`))}function Kl(e){for(let[t,o]of[["t","top"],["tr","top right"],["r","right"],["br","bottom right"],["b","bottom"],["bl","bottom left"],["l","left"],["tl","top left"]])e.utilities.suggest(`bg-gradient-to-${t}`,()=>[]),e.utilities.static(`bg-gradient-to-${t}`,()=>[l("--tw-gradient-position",`to ${o} in oklab`),l("background-image","linear-gradient(var(--tw-gradient-stops))")]);e.utilities.suggest("bg-left-top",()=>[]),e.utilities.static("bg-left-top",()=>[l("background-position","left top")]),e.utilities.suggest("bg-right-top",()=>[]),e.utilities.static("bg-right-top",()=>[l("background-position","right top")]),e.utilities.suggest("bg-left-bottom",()=>[]),e.utilities.static("bg-left-bottom",()=>[l("background-position","left bottom")]),e.utilities.suggest("bg-right-bottom",()=>[]),e.utilities.static("bg-right-bottom",()=>[l("background-position","right bottom")]),e.utilities.suggest("object-left-top",()=>[]),e.utilities.static("object-left-top",()=>[l("object-position","left top")]),e.utilities.suggest("object-right-top",()=>[]),e.utilities.static("object-right-top",()=>[l("object-position","right top")]),e.utilities.suggest("object-left-bottom",()=>[]),e.utilities.static("object-left-bottom",()=>[l("object-position","left bottom")]),e.utilities.suggest("object-right-bottom",()=>[]),e.utilities.static("object-right-bottom",()=>[l("object-position","right bottom")]),e.utilities.suggest("max-w-screen",()=>[]),e.utilities.functional("max-w-screen",t=>{if(!t.value||t.value.kind==="arbitrary")return;let o=e.theme.resolve(t.value.value,["--breakpoint"]);if(o)return[l("max-width",o)]}),e.utilities.suggest("overflow-ellipsis",()=>[]),e.utilities.static("overflow-ellipsis",()=>[l("text-overflow","ellipsis")]),e.utilities.suggest("decoration-slice",()=>[]),e.utilities.static("decoration-slice",()=>[l("-webkit-box-decoration-break","slice"),l("box-decoration-break","slice")]),e.utilities.suggest("decoration-clone",()=>[]),e.utilities.static("decoration-clone",()=>[l("-webkit-box-decoration-break","clone"),l("box-decoration-break","clone")]),e.utilities.suggest("flex-shrink",()=>[]),e.utilities.functional("flex-shrink",t=>{if(!t.modifier){if(!t.value)return[l("flex-shrink","1")];if(t.value.kind==="arbitrary")return[l("flex-shrink",t.value.value)];if(T(t.value.value))return[l("flex-shrink",t.value.value)]}}),e.utilities.suggest("flex-grow",()=>[]),e.utilities.functional("flex-grow",t=>{if(!t.modifier){if(!t.value)return[l("flex-grow","1")];if(t.value.kind==="arbitrary")return[l("flex-grow",t.value.value)];if(T(t.value.value))return[l("flex-grow",t.value.value)]}}),e.utilities.suggest("order-none",()=>[]),e.utilities.static("order-none",()=>[l("order","0")]),e.utilities.suggest("break-words",()=>[]),e.utilities.static("break-words",()=>[l("overflow-wrap","break-word")])}function Ul(e,t){let o=e.theme.screens||{},n=t.variants.get("min")?.order??0,r=[];for(let[i,u]of Object.entries(o)){let c=function(b){t.variants.static(i,g=>{g.nodes=[q("@media",h,g.nodes)]},{order:b})};var s=c;let d=t.variants.get(i),f=t.theme.resolveValue(i,["--breakpoint"]);if(d&&f&&!t.theme.hasDefault(`--breakpoint-${i}`))continue;let p=!0;typeof u=="string"&&(p=!1);let h=Fl(u);p?r.push(c):c(n)}if(r.length!==0){for(let[,i]of t.variants.variants)i.order>n&&(i.order+=r.length);t.variants.compareFns=new Map(Array.from(t.variants.compareFns).map(([i,u])=>(i>n&&(i+=r.length),[i,u])));for(let[i,u]of r.entries())u(n+i+1)}}function Fl(e){return(Array.isArray(e)?e:[e]).map(t=>typeof t=="string"?{min:t}:t&&typeof t=="object"?t:null).map(t=>{if(t===null)return null;if("raw"in t)return t.raw;let o="";return t.max!==void 0&&(o+=`${t.max} >= `),o+="width",t.min!==void 0&&(o+=` >= ${t.min}`),`(${o})`}).filter(Boolean).join(", ")}function Ml(e,t){let o=e.theme.aria||{},n=e.theme.supports||{},r=e.theme.data||{};if(Object.keys(o).length>0){let s=t.variants.get("aria"),i=s?.applyFn,u=s?.compounds;t.variants.functional("aria",(c,d)=>{let f=d.value;return f&&f.kind==="named"&&f.value in o?i?.(c,{...d,value:{kind:"arbitrary",value:o[f.value]}}):i?.(c,d)},{compounds:u})}if(Object.keys(n).length>0){let s=t.variants.get("supports"),i=s?.applyFn,u=s?.compounds;t.variants.functional("supports",(c,d)=>{let f=d.value;return f&&f.kind==="named"&&f.value in n?i?.(c,{...d,value:{kind:"arbitrary",value:n[f.value]}}):i?.(c,d)},{compounds:u})}if(Object.keys(r).length>0){let s=t.variants.get("data"),i=s?.applyFn,u=s?.compounds;t.variants.functional("data",(c,d)=>{let f=d.value;return f&&f.kind==="named"&&f.value in r?i?.(c,{...d,value:{kind:"arbitrary",value:r[f.value]}}):i?.(c,d)},{compounds:u})}}var _l=/^[a-z]+$/;async function Wl({designSystem:e,base:t,ast:o,loadModule:n,sources:r}){let s=0,i=[],u=[];F(o,(p,h)=>{if(p.kind!=="at-rule")return;let b=Jn(h);if(p.name==="@plugin"){if(b.parent!==null)throw new Error("`@plugin` cannot be nested.");let g=p.params.slice(1,-1);if(g.length===0)throw new Error("`@plugin` must have a path.");let w={};for(let $ of p.nodes??[]){if($.kind!=="declaration")throw new Error(`Unexpected \`@plugin\` option:

${pe([$])}

\`@plugin\` options must be a flat list of declarations.`);if($.value===void 0)continue;let A=$.value,y=L(A,",").map(x=>{if(x=x.trim(),x==="null")return null;if(x==="true")return!0;if(x==="false")return!1;if(Number.isNaN(Number(x))){if(x[0]==='"'&&x[x.length-1]==='"'||x[0]==="'"&&x[x.length-1]==="'")return x.slice(1,-1);if(x[0]==="{"&&x[x.length-1]==="}")throw new Error(`Unexpected \`@plugin\` option: Value of declaration \`${pe([$]).trim()}\` is not supported.

Using an object as a plugin option is currently only supported in JavaScript configuration files.`)}else return Number(x);return x});w[$.property]=y.length===1?y[0]:y}return i.push([{id:g,base:b.context.base,reference:!!b.context.reference,src:p.src},Object.keys(w).length>0?w:null]),s|=4,R.Replace([])}if(p.name==="@config"){if(p.nodes.length>0)throw new Error("`@config` cannot have a body.");if(b.parent!==null)throw new Error("`@config` cannot be nested.");return u.push({id:p.params.slice(1,-1),base:b.context.base,reference:!!b.context.reference,src:p.src}),s|=4,R.Replace([])}}),Kl(e);let c=e.resolveThemeValue;if(e.resolveThemeValue=function(p,h){return p.startsWith("--")?c(p,h):(s|=bo({designSystem:e,base:t,ast:o,sources:r,configs:[],pluginDetails:[]}),e.resolveThemeValue(p,h))},!i.length&&!u.length)return 0;let[d,f]=await Promise.all([Promise.all(u.map(async({id:p,base:h,reference:b,src:g})=>{let w=await n(p,h,"config");return{path:p,base:w.base,config:w.module,reference:b,src:g}})),Promise.all(i.map(async([{id:p,base:h,reference:b,src:g},w])=>{let $=await n(p,h,"plugin");return{path:p,base:$.base,plugin:$.module,options:w,reference:b,src:g}}))]);return s|=bo({designSystem:e,base:t,ast:o,sources:r,configs:d,pluginDetails:f}),s}function bo({designSystem:e,base:t,ast:o,sources:n,configs:r,pluginDetails:s}){let i=0,u=[...s.map(g=>{if(!g.options)return{config:{plugins:[g.plugin]},base:g.base,reference:g.reference,src:g.src};if("__isOptionsFunction"in g.plugin)return{config:{plugins:[g.plugin(g.options)]},base:g.base,reference:g.reference,src:g.src};throw new Error(`The plugin "${g.path}" does not accept options`)}),...r],{resolvedConfig:c}=ko(e,[{config:jl(e.theme),base:t,reference:!0,src:void 0},...u,{config:{plugins:[Ol]},base:t,reference:!0,src:void 0}]),{resolvedConfig:d,replacedThemeKeys:f}=ko(e,u),p={designSystem:e,ast:o,resolvedConfig:c,featuresRef:{set current(g){i|=g}}},h=fo({...p,referenceMode:!1,src:void 0}),b=e.resolveThemeValue;e.resolveThemeValue=function(g,w){if(g[0]==="-"&&g[1]==="-")return b(g,w);let $=h.theme(g,void 0);if(Array.isArray($)&&$.length===2)return $[0];if(Array.isArray($))return $.join(", ");if(typeof $=="object"&&$!==null&&"DEFAULT"in $)return $.DEFAULT;if(typeof $=="string")return $};for(let{handler:g,reference:w,src:$}of c.plugins){let A=fo({...p,referenceMode:w??!1,src:$});g(A)}if(li(e,d,f),Al(e,d),Ml(d,e),Ul(d,e),Rl(d,e),!e.theme.prefix&&c.prefix){if(c.prefix.endsWith("-")&&(c.prefix=c.prefix.slice(0,-1),console.warn(`The prefix "${c.prefix}" is invalid. Prefixes must be lowercase ASCII letters (a-z) only and is written as a variant before all utilities. We have fixed up the prefix for you. Remove the trailing \`-\` to silence this warning.`)),!_l.test(c.prefix))throw new Error(`The prefix "${c.prefix}" is invalid. Prefixes must be lowercase ASCII letters (a-z) only.`);e.theme.prefix=c.prefix}if(!e.important&&c.important===!0&&(e.important=!0),typeof c.important=="string"){let g=c.important;F(o,(w,$)=>{if(w.kind!=="at-rule"||w.name!=="@tailwind"||w.params!=="utilities")return;let A=Jn($);return A.parent?.kind==="rule"&&A.parent.selector===g?R.Stop:R.ReplaceStop(H(g,[w]))})}for(let g of c.blocklist)e.invalidCandidates.add(g);for(let g of c.content.files){if("raw"in g)throw new Error(`Error in the config file/plugin/preset. The \`content\` key contains a \`raw\` entry:

${JSON.stringify(g,null,2)}

This feature is not currently supported.`);let w=!1;g.pattern[0]=="!"&&(w=!0,g.pattern=g.pattern.slice(1)),n.push({...g,negated:w})}return i}function Ll(e){let t=[0];for(let r=0;r<e.length;r++)e.charCodeAt(r)===10&&t.push(r+1);function o(r){let s=0,i=t.length;for(;i>0;){let c=(i|0)>>1,d=s+c;t[d]<=r?(s=d+1,i=i-c-1):i=c}s-=1;let u=r-t[s];return{line:s+1,column:u}}function n({line:r,column:s}){r-=1,r=Math.min(Math.max(r,0),t.length-1);let i=t[r],u=t[r+1]??i;return Math.min(Math.max(i+s,0),u)}return{find:o,findOffset:n}}function Dl({ast:e}){let t=new W(r=>Ll(r.code)),o=new W(r=>({url:r.file,content:r.code,ignore:!1})),n={file:null,sources:[],mappings:[]};F(e,r=>{if(!r.src||!r.dst)return;let s=o.get(r.src[0]);if(!s.content)return;let i=t.get(r.src[0]),u=t.get(r.dst[0]),c=s.content.slice(r.src[1],r.src[2]),d=0;for(let h of c.split(`
`)){if(h.trim()!==""){let b=i.find(r.src[1]+d),g=u.find(r.dst[1]);n.mappings.push({name:null,originalPosition:{source:s,...b},generatedPosition:g})}d+=h.length,d+=1}let f=i.find(r.src[2]),p=u.find(r.dst[2]);n.mappings.push({name:null,originalPosition:{source:s,...f},generatedPosition:p})});for(let r of t.keys())n.sources.push(o.get(r));return n.mappings.sort((r,s)=>r.generatedPosition.line-s.generatedPosition.line||r.generatedPosition.column-s.generatedPosition.column||(r.originalPosition?.line??0)-(s.originalPosition?.line??0)||(r.originalPosition?.column??0)-(s.originalPosition?.column??0)),n}var Fo=/^(-?\d+)\.\.(-?\d+)(?:\.\.(-?\d+))?$/;function Xn(e){let t=e.indexOf("{");if(t===-1)return[e];let o=[],n=e.slice(0,t),r=e.slice(t),s=0,i=r.lastIndexOf("}");for(let p=0;p<r.length;p++){let h=r[p];if(h==="{")s++;else if(h==="}"&&(s--,s===0)){i=p;break}}if(i===-1)throw new Error(`The pattern \`${e}\` is not balanced.`);let u=r.slice(1,i),c=r.slice(i+1),d;Il(u)?d=Pl(u):d=L(u,","),d=d.flatMap(p=>Xn(p));let f=Xn(c);for(let p of f)for(let h of d)o.push(n+h+p);return o}function Il(e){return Fo.test(e)}function Pl(e){let t=e.match(Fo);if(!t)return[e];let[,o,n,r]=t,s=r?parseInt(r,10):void 0,i=[];if(/^-?\d+$/.test(o)&&/^-?\d+$/.test(n)){let u=parseInt(o,10),c=parseInt(n,10);if(s===void 0&&(s=u<=c?1:-1),s===0)throw new Error("Step cannot be zero in sequence expansion.");let d=u<c;d&&s<0&&(s=-s),!d&&s>0&&(s=-s);for(let f=u;d?f<=c:f>=c;f+=s)i.push(f.toString())}return i}function Bl(e,t){let o=new Set,n=new Set,r=[];function s(i,u=[]){if(e.has(i)&&!o.has(i)){n.has(i)&&t.onCircularDependency?.(u,i),n.add(i);for(let c of e.get(i)??[])u.push(i),s(c,u),u.pop();o.add(i),n.delete(i),r.push(i)}}for(let i of e.keys())s(i);return r}var ql=/^[a-z]+$/,Mo=(e=>(e[e.None=0]="None",e[e.AtProperty=1]="AtProperty",e[e.ColorMix=2]="ColorMix",e[e.All=3]="All",e))(Mo||{});function Hl(){throw new Error("No `loadModule` function provided to `compile`")}function Yl(){throw new Error("No `loadStylesheet` function provided to `compile`")}function Gl(e){let t=0,o=null;for(let n of L(e," "))n==="reference"?t|=2:n==="inline"?t|=1:n==="default"?t|=4:n==="static"?t|=8:n.startsWith("prefix(")&&n.endsWith(")")&&(o=n.slice(7,-1));return[t,o]}var _o=(e=>(e[e.None=0]="None",e[e.AtApply=1]="AtApply",e[e.AtImport=2]="AtImport",e[e.JsPluginCompat=4]="JsPluginCompat",e[e.ThemeFunction=8]="ThemeFunction",e[e.Utilities=16]="Utilities",e[e.Variants=32]="Variants",e[e.AtTheme=64]="AtTheme",e))(_o||{});async function Xl(e,{base:t="",from:o,loadModule:n=Hl,loadStylesheet:r=Yl}={}){let s=0;e=[Ce({base:t},e)],s|=await Ko(e,t,r,0,o!==void 0);let i=null,u=new Ar,c=new Map,d=new Map,f=[],p=null,h=null,b=[],g=[],w=[],$=[],A=null;F(e,(x,U)=>{if(x.kind!=="at-rule")return;let E=Jn(U);if(x.name==="@tailwind"&&(x.params==="utilities"||x.params.startsWith("utilities"))){if(h!==null)return R.Replace([]);if(E.context.reference)return R.Replace([]);let N=L(x.params," ");for(let _ of N)if(_.startsWith("source(")){let O=_.slice(7,-1);if(O==="none"){A=O;continue}if(O[0]==='"'&&O[O.length-1]!=='"'||O[0]==="'"&&O[O.length-1]!=="'"||O[0]!=="'"&&O[0]!=='"')throw new Error("`source(\u2026)` paths must be quoted.");A={base:E.context.sourceBase??E.context.base,pattern:O.slice(1,-1)}}h=x,s|=16}if(x.name==="@utility"){if(E.parent!==null)throw new Error("`@utility` cannot be nested.");if(x.nodes.length===0)throw new Error(`\`@utility ${x.params}\` is empty. Utilities should include at least one property.`);let N=Jr(x);if(N===null){if(!x.params.endsWith("-*")){if(x.params.endsWith("*"))throw new Error(`\`@utility ${x.params}\` defines an invalid utility name. A functional utility must end in \`-*\`.`);if(x.params.includes("*"))throw new Error(`\`@utility ${x.params}\` defines an invalid utility name. The dynamic portion marked by \`-*\` must appear once at the end.`)}throw new Error(`\`@utility ${x.params}\` defines an invalid utility name. Utilities should be alphanumeric and start with a lowercase letter.`)}f.push(N)}if(x.name==="@source"){if(x.nodes.length>0)throw new Error("`@source` cannot have a body.");if(E.parent!==null)throw new Error("`@source` cannot be nested.");let N=!1,_=!1,O=x.params;if(O[0]==="n"&&O.startsWith("not ")&&(N=!0,O=O.slice(4)),O[0]==="i"&&O.startsWith("inline(")&&(_=!0,O=O.slice(7,-1)),O[0]==='"'&&O[O.length-1]!=='"'||O[0]==="'"&&O[O.length-1]!=="'"||O[0]!=="'"&&O[0]!=='"')throw new Error("`@source` paths must be quoted.");let M=O.slice(1,-1);if(_){let D=N?$:w,P=L(M," ");for(let ie of P)for(let le of Xn(ie))D.push(le)}else g.push({base:E.context.base,pattern:M,negated:N});return R.ReplaceSkip([])}if(x.name==="@variant"&&(E.parent===null?x.nodes.length===0?x.name="@custom-variant":(F(x.nodes,N=>{if(N.kind==="at-rule"&&N.name==="@slot")return x.name="@custom-variant",R.Stop}),x.name==="@variant"&&b.push(x)):b.push(x)),x.name==="@custom-variant"){if(E.parent!==null)throw new Error("`@custom-variant` cannot be nested.");let[N,_]=L(x.params," ");if(!Ro.test(N))throw new Error(`\`@custom-variant ${N}\` defines an invalid variant name. Variants should only contain alphanumeric, dashes, or underscore characters and start with a lowercase letter or number.`);if(x.nodes.length>0&&_)throw new Error(`\`@custom-variant ${N}\` cannot have both a selector and a body.`);if(x.nodes.length===0){if(!_)throw new Error(`\`@custom-variant ${N}\` has no selector or body.`);let O=L(_.slice(1,-1),",");if(O.length===0||O.some(P=>P.trim()===""))throw new Error(`\`@custom-variant ${N} (${O.join(",")})\` selector is invalid.`);let M=[],D=[];for(let P of O)P=P.trim(),P[0]==="@"?M.push(P):D.push(P);c.set(N,P=>{P.variants.static(N,ie=>{let le=[];D.length>0&&le.push(H(D.join(", "),ie.nodes));for(let a of M)le.push(J(a,ie.nodes));ie.nodes=le},{compounds:Ge([...D,...M])})}),d.set(N,new Set)}else{let O=new Set;F(x.nodes,M=>{M.kind==="at-rule"&&M.name==="@variant"&&O.add(M.params)}),c.set(N,M=>{M.variants.fromAst(N,x.nodes,M)}),d.set(N,O)}return R.ReplaceSkip([])}if(x.name==="@media"){let N=L(x.params," "),_=[];for(let O of N)if(O.startsWith("source(")){let M=O.slice(7,-1);F(x.nodes,D=>{if(D.kind==="at-rule"&&D.name==="@tailwind"&&D.params==="utilities")return D.params+=` source(${M})`,R.ReplaceStop([Ce({sourceBase:E.context.base},[D])])})}else if(O.startsWith("theme(")){let M=O.slice(6,-1),D=M.includes("reference");F(x.nodes,P=>{if(P.kind!=="context"){if(P.kind!=="at-rule"){if(D)throw new Error('Files imported with `@import "\u2026" theme(reference)` must only contain `@theme` blocks.\nUse `@reference "\u2026";` instead.');return R.Continue}if(P.name==="@theme")return P.params+=" "+M,R.Skip}})}else if(O.startsWith("prefix(")){let M=O.slice(7,-1);F(x.nodes,D=>{if(D.kind==="at-rule"&&D.name==="@theme")return D.params+=` prefix(${M})`,R.Skip})}else O==="important"?i=!0:O==="reference"?x.nodes=[Ce({reference:!0},x.nodes)]:_.push(O);if(_.length>0)x.params=_.join(" ");else if(N.length>0)return R.Replace(x.nodes);return R.Continue}if(x.name==="@theme"){let[N,_]=Gl(x.params);if(s|=64,E.context.reference&&(N|=2),_){if(!ql.test(_))throw new Error(`The prefix "${_}" is invalid. Prefixes must be lowercase ASCII letters (a-z) only.`);u.prefix=_}return F(x.nodes,O=>{if(O.kind==="at-rule"&&O.name==="@keyframes")return u.addKeyframes(O),R.Skip;if(O.kind==="comment")return;if(O.kind==="declaration"&&O.property.startsWith("--")){u.add(wn(O.property),O.value??"",N,O.src);return}let M=pe([q(x.name,x.params,[O])]).split(`
`).map((D,P,ie)=>`${P===0||P>=ie.length-2?" ":">"} ${D}`).join(`
`);throw new Error(`\`@theme\` blocks must only contain custom properties or \`@keyframes\`.

${M}`)}),p?R.ReplaceSkip([]):(p=H(":root, :host",[]),p.src=x.src,R.ReplaceSkip(p))}});let y=vl(u);if(i&&(y.important=i),$.length>0)for(let x of $)y.invalidCandidates.add(x);s|=await Wl({designSystem:y,base:t,ast:e,loadModule:n,sources:g});for(let x of c.keys())y.variants.static(x,()=>{});for(let x of Bl(d,{onCircularDependency(U,E){let N=pe(U.map((_,O)=>q("@custom-variant",_,[q("@variant",U[O+1]??E,[])]))).replaceAll(";"," { \u2026 }").replace(`@custom-variant ${E} {`,`@custom-variant ${E} { /* \u2190 */`);throw new Error(`Circular dependency detected in custom variants:

${N}`)}}))c.get(x)?.(y);for(let x of f)x(y);if(p){let x=[];for(let[E,N]of y.theme.entries()){if(N.options&2)continue;let _=l(Cn(E),N.value);_.src=N.src,x.push(_)}let U=y.theme.getKeyframes();for(let E of U)e.push(Ce({theme:!0},[B([E])]));p.nodes=[Ce({theme:!0},x)]}if(s|=ot(e,y),s|=nt(e,y),s|=Xe(e,y),h){let x=h;x.kind="context",x.context={}}return F(e,x=>{if(x.kind==="at-rule")return x.name==="@utility"?R.Replace([]):R.Skip}),{designSystem:y,ast:e,sources:g,root:A,utilitiesNode:h,features:s,inlineCandidates:w}}async function Wo(e,t={}){let{designSystem:o,ast:n,sources:r,root:s,utilitiesNode:i,features:u,inlineCandidates:c}=await Xl(e,t);n.unshift(yo(`! tailwindcss v${xr} | MIT License | https://tailwindcss.com `));function d(g){o.invalidCandidates.add(g)}let f=new Set,p=null,h=0,b=!1;for(let g of c)o.invalidCandidates.has(g)||(f.add(g),b=!0);return{sources:r,root:s,features:u,build(g){if(u===0)return e;if(!i)return p??(p=Le(n,o,t.polyfills)),p;let w=b,$=!1;b=!1;let A=f.size;for(let x of g)if(!o.invalidCandidates.has(x))if(x[0]==="-"&&x[1]==="-"){let U=o.theme.markUsedVariable(x);w||(w=U),$||($=U)}else f.add(x),w||(w=f.size!==A);if(!w)return p??(p=Le(n,o,t.polyfills)),p;let y=En(f,o,{onInvalidCandidate:d}).astNodes;return t.from&&F(y,x=>{x.src??(x.src=i.src)}),!$&&h===y.length?(p??(p=Le(n,o,t.polyfills)),p):(h=y.length,i.nodes=y,p=Le(n,o,t.polyfills),p)}}}async function Tn(e,t={}){let o=Zn(e,{from:t.from}),n=await Wo(o,t),r=o,s=e;return{...n,build(i){let u=n.build(i);return u===r||(s=pe(u,!!t.from),r=u),s},buildSourceMap(){return Dl({ast:r})}}}var Rn={tailwindcss:`@layer theme, base, components, utilities;

@layer theme {
  @theme default {
    --font-sans:
      ui-sans-serif, system-ui, sans-serif, "Apple Color Emoji",
      "Segoe UI Emoji", "Segoe UI Symbol", "Noto Color Emoji";
    --font-serif: ui-serif, Georgia, Cambria, "Times New Roman", Times, serif;
    --font-mono:
      ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono",
      "Courier New", monospace;

    --color-red-50: oklch(97.1% 0.013 17.38);
    --color-red-100: oklch(93.6% 0.032 17.717);
    --color-red-200: oklch(88.5% 0.062 18.334);
    --color-red-300: oklch(80.8% 0.114 19.571);
    --color-red-400: oklch(70.4% 0.191 22.216);
    --color-red-500: oklch(63.7% 0.237 25.331);
    --color-red-600: oklch(57.7% 0.245 27.325);
    --color-red-700: oklch(50.5% 0.213 27.518);
    --color-red-800: oklch(44.4% 0.177 26.899);
    --color-red-900: oklch(39.6% 0.141 25.723);
    --color-red-950: oklch(25.8% 0.092 26.042);

    --color-orange-50: oklch(98% 0.016 73.684);
    --color-orange-100: oklch(95.4% 0.038 75.164);
    --color-orange-200: oklch(90.1% 0.076 70.697);
    --color-orange-300: oklch(83.7% 0.128 66.29);
    --color-orange-400: oklch(75% 0.183 55.934);
    --color-orange-500: oklch(70.5% 0.213 47.604);
    --color-orange-600: oklch(64.6% 0.222 41.116);
    --color-orange-700: oklch(55.3% 0.195 38.402);
    --color-orange-800: oklch(47% 0.157 37.304);
    --color-orange-900: oklch(40.8% 0.123 38.172);
    --color-orange-950: oklch(26.6% 0.079 36.259);

    --color-amber-50: oklch(98.7% 0.022 95.277);
    --color-amber-100: oklch(96.2% 0.059 95.617);
    --color-amber-200: oklch(92.4% 0.12 95.746);
    --color-amber-300: oklch(87.9% 0.169 91.605);
    --color-amber-400: oklch(82.8% 0.189 84.429);
    --color-amber-500: oklch(76.9% 0.188 70.08);
    --color-amber-600: oklch(66.6% 0.179 58.318);
    --color-amber-700: oklch(55.5% 0.163 48.998);
    --color-amber-800: oklch(47.3% 0.137 46.201);
    --color-amber-900: oklch(41.4% 0.112 45.904);
    --color-amber-950: oklch(27.9% 0.077 45.635);

    --color-yellow-50: oklch(98.7% 0.026 102.212);
    --color-yellow-100: oklch(97.3% 0.071 103.193);
    --color-yellow-200: oklch(94.5% 0.129 101.54);
    --color-yellow-300: oklch(90.5% 0.182 98.111);
    --color-yellow-400: oklch(85.2% 0.199 91.936);
    --color-yellow-500: oklch(79.5% 0.184 86.047);
    --color-yellow-600: oklch(68.1% 0.162 75.834);
    --color-yellow-700: oklch(55.4% 0.135 66.442);
    --color-yellow-800: oklch(47.6% 0.114 61.907);
    --color-yellow-900: oklch(42.1% 0.095 57.708);
    --color-yellow-950: oklch(28.6% 0.066 53.813);

    --color-lime-50: oklch(98.6% 0.031 120.757);
    --color-lime-100: oklch(96.7% 0.067 122.328);
    --color-lime-200: oklch(93.8% 0.127 124.321);
    --color-lime-300: oklch(89.7% 0.196 126.665);
    --color-lime-400: oklch(84.1% 0.238 128.85);
    --color-lime-500: oklch(76.8% 0.233 130.85);
    --color-lime-600: oklch(64.8% 0.2 131.684);
    --color-lime-700: oklch(53.2% 0.157 131.589);
    --color-lime-800: oklch(45.3% 0.124 130.933);
    --color-lime-900: oklch(40.5% 0.101 131.063);
    --color-lime-950: oklch(27.4% 0.072 132.109);

    --color-green-50: oklch(98.2% 0.018 155.826);
    --color-green-100: oklch(96.2% 0.044 156.743);
    --color-green-200: oklch(92.5% 0.084 155.995);
    --color-green-300: oklch(87.1% 0.15 154.449);
    --color-green-400: oklch(79.2% 0.209 151.711);
    --color-green-500: oklch(72.3% 0.219 149.579);
    --color-green-600: oklch(62.7% 0.194 149.214);
    --color-green-700: oklch(52.7% 0.154 150.069);
    --color-green-800: oklch(44.8% 0.119 151.328);
    --color-green-900: oklch(39.3% 0.095 152.535);
    --color-green-950: oklch(26.6% 0.065 152.934);

    --color-emerald-50: oklch(97.9% 0.021 166.113);
    --color-emerald-100: oklch(95% 0.052 163.051);
    --color-emerald-200: oklch(90.5% 0.093 164.15);
    --color-emerald-300: oklch(84.5% 0.143 164.978);
    --color-emerald-400: oklch(76.5% 0.177 163.223);
    --color-emerald-500: oklch(69.6% 0.17 162.48);
    --color-emerald-600: oklch(59.6% 0.145 163.225);
    --color-emerald-700: oklch(50.8% 0.118 165.612);
    --color-emerald-800: oklch(43.2% 0.095 166.913);
    --color-emerald-900: oklch(37.8% 0.077 168.94);
    --color-emerald-950: oklch(26.2% 0.051 172.552);

    --color-teal-50: oklch(98.4% 0.014 180.72);
    --color-teal-100: oklch(95.3% 0.051 180.801);
    --color-teal-200: oklch(91% 0.096 180.426);
    --color-teal-300: oklch(85.5% 0.138 181.071);
    --color-teal-400: oklch(77.7% 0.152 181.912);
    --color-teal-500: oklch(70.4% 0.14 182.503);
    --color-teal-600: oklch(60% 0.118 184.704);
    --color-teal-700: oklch(51.1% 0.096 186.391);
    --color-teal-800: oklch(43.7% 0.078 188.216);
    --color-teal-900: oklch(38.6% 0.063 188.416);
    --color-teal-950: oklch(27.7% 0.046 192.524);

    --color-cyan-50: oklch(98.4% 0.019 200.873);
    --color-cyan-100: oklch(95.6% 0.045 203.388);
    --color-cyan-200: oklch(91.7% 0.08 205.041);
    --color-cyan-300: oklch(86.5% 0.127 207.078);
    --color-cyan-400: oklch(78.9% 0.154 211.53);
    --color-cyan-500: oklch(71.5% 0.143 215.221);
    --color-cyan-600: oklch(60.9% 0.126 221.723);
    --color-cyan-700: oklch(52% 0.105 223.128);
    --color-cyan-800: oklch(45% 0.085 224.283);
    --color-cyan-900: oklch(39.8% 0.07 227.392);
    --color-cyan-950: oklch(30.2% 0.056 229.695);

    --color-sky-50: oklch(97.7% 0.013 236.62);
    --color-sky-100: oklch(95.1% 0.026 236.824);
    --color-sky-200: oklch(90.1% 0.058 230.902);
    --color-sky-300: oklch(82.8% 0.111 230.318);
    --color-sky-400: oklch(74.6% 0.16 232.661);
    --color-sky-500: oklch(68.5% 0.169 237.323);
    --color-sky-600: oklch(58.8% 0.158 241.966);
    --color-sky-700: oklch(50% 0.134 242.749);
    --color-sky-800: oklch(44.3% 0.11 240.79);
    --color-sky-900: oklch(39.1% 0.09 240.876);
    --color-sky-950: oklch(29.3% 0.066 243.157);

    --color-blue-50: oklch(97% 0.014 254.604);
    --color-blue-100: oklch(93.2% 0.032 255.585);
    --color-blue-200: oklch(88.2% 0.059 254.128);
    --color-blue-300: oklch(80.9% 0.105 251.813);
    --color-blue-400: oklch(70.7% 0.165 254.624);
    --color-blue-500: oklch(62.3% 0.214 259.815);
    --color-blue-600: oklch(54.6% 0.245 262.881);
    --color-blue-700: oklch(48.8% 0.243 264.376);
    --color-blue-800: oklch(42.4% 0.199 265.638);
    --color-blue-900: oklch(37.9% 0.146 265.522);
    --color-blue-950: oklch(28.2% 0.091 267.935);

    --color-indigo-50: oklch(96.2% 0.018 272.314);
    --color-indigo-100: oklch(93% 0.034 272.788);
    --color-indigo-200: oklch(87% 0.065 274.039);
    --color-indigo-300: oklch(78.5% 0.115 274.713);
    --color-indigo-400: oklch(67.3% 0.182 276.935);
    --color-indigo-500: oklch(58.5% 0.233 277.117);
    --color-indigo-600: oklch(51.1% 0.262 276.966);
    --color-indigo-700: oklch(45.7% 0.24 277.023);
    --color-indigo-800: oklch(39.8% 0.195 277.366);
    --color-indigo-900: oklch(35.9% 0.144 278.697);
    --color-indigo-950: oklch(25.7% 0.09 281.288);

    --color-violet-50: oklch(96.9% 0.016 293.756);
    --color-violet-100: oklch(94.3% 0.029 294.588);
    --color-violet-200: oklch(89.4% 0.057 293.283);
    --color-violet-300: oklch(81.1% 0.111 293.571);
    --color-violet-400: oklch(70.2% 0.183 293.541);
    --color-violet-500: oklch(60.6% 0.25 292.717);
    --color-violet-600: oklch(54.1% 0.281 293.009);
    --color-violet-700: oklch(49.1% 0.27 292.581);
    --color-violet-800: oklch(43.2% 0.232 292.759);
    --color-violet-900: oklch(38% 0.189 293.745);
    --color-violet-950: oklch(28.3% 0.141 291.089);

    --color-purple-50: oklch(97.7% 0.014 308.299);
    --color-purple-100: oklch(94.6% 0.033 307.174);
    --color-purple-200: oklch(90.2% 0.063 306.703);
    --color-purple-300: oklch(82.7% 0.119 306.383);
    --color-purple-400: oklch(71.4% 0.203 305.504);
    --color-purple-500: oklch(62.7% 0.265 303.9);
    --color-purple-600: oklch(55.8% 0.288 302.321);
    --color-purple-700: oklch(49.6% 0.265 301.924);
    --color-purple-800: oklch(43.8% 0.218 303.724);
    --color-purple-900: oklch(38.1% 0.176 304.987);
    --color-purple-950: oklch(29.1% 0.149 302.717);

    --color-fuchsia-50: oklch(97.7% 0.017 320.058);
    --color-fuchsia-100: oklch(95.2% 0.037 318.852);
    --color-fuchsia-200: oklch(90.3% 0.076 319.62);
    --color-fuchsia-300: oklch(83.3% 0.145 321.434);
    --color-fuchsia-400: oklch(74% 0.238 322.16);
    --color-fuchsia-500: oklch(66.7% 0.295 322.15);
    --color-fuchsia-600: oklch(59.1% 0.293 322.896);
    --color-fuchsia-700: oklch(51.8% 0.253 323.949);
    --color-fuchsia-800: oklch(45.2% 0.211 324.591);
    --color-fuchsia-900: oklch(40.1% 0.17 325.612);
    --color-fuchsia-950: oklch(29.3% 0.136 325.661);

    --color-pink-50: oklch(97.1% 0.014 343.198);
    --color-pink-100: oklch(94.8% 0.028 342.258);
    --color-pink-200: oklch(89.9% 0.061 343.231);
    --color-pink-300: oklch(82.3% 0.12 346.018);
    --color-pink-400: oklch(71.8% 0.202 349.761);
    --color-pink-500: oklch(65.6% 0.241 354.308);
    --color-pink-600: oklch(59.2% 0.249 0.584);
    --color-pink-700: oklch(52.5% 0.223 3.958);
    --color-pink-800: oklch(45.9% 0.187 3.815);
    --color-pink-900: oklch(40.8% 0.153 2.432);
    --color-pink-950: oklch(28.4% 0.109 3.907);

    --color-rose-50: oklch(96.9% 0.015 12.422);
    --color-rose-100: oklch(94.1% 0.03 12.58);
    --color-rose-200: oklch(89.2% 0.058 10.001);
    --color-rose-300: oklch(81% 0.117 11.638);
    --color-rose-400: oklch(71.2% 0.194 13.428);
    --color-rose-500: oklch(64.5% 0.246 16.439);
    --color-rose-600: oklch(58.6% 0.253 17.585);
    --color-rose-700: oklch(51.4% 0.222 16.935);
    --color-rose-800: oklch(45.5% 0.188 13.697);
    --color-rose-900: oklch(41% 0.159 10.272);
    --color-rose-950: oklch(27.1% 0.105 12.094);

    --color-slate-50: oklch(98.4% 0.003 247.858);
    --color-slate-100: oklch(96.8% 0.007 247.896);
    --color-slate-200: oklch(92.9% 0.013 255.508);
    --color-slate-300: oklch(86.9% 0.022 252.894);
    --color-slate-400: oklch(70.4% 0.04 256.788);
    --color-slate-500: oklch(55.4% 0.046 257.417);
    --color-slate-600: oklch(44.6% 0.043 257.281);
    --color-slate-700: oklch(37.2% 0.044 257.287);
    --color-slate-800: oklch(27.9% 0.041 260.031);
    --color-slate-900: oklch(20.8% 0.042 265.755);
    --color-slate-950: oklch(12.9% 0.042 264.695);

    --color-gray-50: oklch(98.5% 0.002 247.839);
    --color-gray-100: oklch(96.7% 0.003 264.542);
    --color-gray-200: oklch(92.8% 0.006 264.531);
    --color-gray-300: oklch(87.2% 0.01 258.338);
    --color-gray-400: oklch(70.7% 0.022 261.325);
    --color-gray-500: oklch(55.1% 0.027 264.364);
    --color-gray-600: oklch(44.6% 0.03 256.802);
    --color-gray-700: oklch(37.3% 0.034 259.733);
    --color-gray-800: oklch(27.8% 0.033 256.848);
    --color-gray-900: oklch(21% 0.034 264.665);
    --color-gray-950: oklch(13% 0.028 261.692);

    --color-zinc-50: oklch(98.5% 0 0);
    --color-zinc-100: oklch(96.7% 0.001 286.375);
    --color-zinc-200: oklch(92% 0.004 286.32);
    --color-zinc-300: oklch(87.1% 0.006 286.286);
    --color-zinc-400: oklch(70.5% 0.015 286.067);
    --color-zinc-500: oklch(55.2% 0.016 285.938);
    --color-zinc-600: oklch(44.2% 0.017 285.786);
    --color-zinc-700: oklch(37% 0.013 285.805);
    --color-zinc-800: oklch(27.4% 0.006 286.033);
    --color-zinc-900: oklch(21% 0.006 285.885);
    --color-zinc-950: oklch(14.1% 0.005 285.823);

    --color-neutral-50: oklch(98.5% 0 0);
    --color-neutral-100: oklch(97% 0 0);
    --color-neutral-200: oklch(92.2% 0 0);
    --color-neutral-300: oklch(87% 0 0);
    --color-neutral-400: oklch(70.8% 0 0);
    --color-neutral-500: oklch(55.6% 0 0);
    --color-neutral-600: oklch(43.9% 0 0);
    --color-neutral-700: oklch(37.1% 0 0);
    --color-neutral-800: oklch(26.9% 0 0);
    --color-neutral-900: oklch(20.5% 0 0);
    --color-neutral-950: oklch(14.5% 0 0);

    --color-stone-50: oklch(98.5% 0.001 106.423);
    --color-stone-100: oklch(97% 0.001 106.424);
    --color-stone-200: oklch(92.3% 0.003 48.717);
    --color-stone-300: oklch(86.9% 0.005 56.366);
    --color-stone-400: oklch(70.9% 0.01 56.259);
    --color-stone-500: oklch(55.3% 0.013 58.071);
    --color-stone-600: oklch(44.4% 0.011 73.639);
    --color-stone-700: oklch(37.4% 0.01 67.558);
    --color-stone-800: oklch(26.8% 0.007 34.298);
    --color-stone-900: oklch(21.6% 0.006 56.043);
    --color-stone-950: oklch(14.7% 0.004 49.25);

    --color-black: #000;
    --color-white: #fff;

    --spacing: 0.25rem;

    --breakpoint-sm: 40rem;
    --breakpoint-md: 48rem;
    --breakpoint-lg: 64rem;
    --breakpoint-xl: 80rem;
    --breakpoint-2xl: 96rem;

    --container-3xs: 16rem;
    --container-2xs: 18rem;
    --container-xs: 20rem;
    --container-sm: 24rem;
    --container-md: 28rem;
    --container-lg: 32rem;
    --container-xl: 36rem;
    --container-2xl: 42rem;
    --container-3xl: 48rem;
    --container-4xl: 56rem;
    --container-5xl: 64rem;
    --container-6xl: 72rem;
    --container-7xl: 80rem;

    --text-xs: 0.75rem;
    --text-xs--line-height: calc(1 / 0.75);
    --text-sm: 0.875rem;
    --text-sm--line-height: calc(1.25 / 0.875);
    --text-base: 1rem;
    --text-base--line-height: calc(1.5 / 1);
    --text-lg: 1.125rem;
    --text-lg--line-height: calc(1.75 / 1.125);
    --text-xl: 1.25rem;
    --text-xl--line-height: calc(1.75 / 1.25);
    --text-2xl: 1.5rem;
    --text-2xl--line-height: calc(2 / 1.5);
    --text-3xl: 1.875rem;
    --text-3xl--line-height: calc(2.25 / 1.875);
    --text-4xl: 2.25rem;
    --text-4xl--line-height: calc(2.5 / 2.25);
    --text-5xl: 3rem;
    --text-5xl--line-height: 1;
    --text-6xl: 3.75rem;
    --text-6xl--line-height: 1;
    --text-7xl: 4.5rem;
    --text-7xl--line-height: 1;
    --text-8xl: 6rem;
    --text-8xl--line-height: 1;
    --text-9xl: 8rem;
    --text-9xl--line-height: 1;

    --font-weight-thin: 100;
    --font-weight-extralight: 200;
    --font-weight-light: 300;
    --font-weight-normal: 400;
    --font-weight-medium: 500;
    --font-weight-semibold: 600;
    --font-weight-bold: 700;
    --font-weight-extrabold: 800;
    --font-weight-black: 900;

    --tracking-tighter: -0.05em;
    --tracking-tight: -0.025em;
    --tracking-normal: 0em;
    --tracking-wide: 0.025em;
    --tracking-wider: 0.05em;
    --tracking-widest: 0.1em;

    --leading-tight: 1.25;
    --leading-snug: 1.375;
    --leading-normal: 1.5;
    --leading-relaxed: 1.625;
    --leading-loose: 2;

    --radius-xs: 0.125rem;
    --radius-sm: 0.25rem;
    --radius-md: 0.375rem;
    --radius-lg: 0.5rem;
    --radius-xl: 0.75rem;
    --radius-2xl: 1rem;
    --radius-3xl: 1.5rem;
    --radius-4xl: 2rem;

    --shadow-2xs: 0 1px rgb(0 0 0 / 0.05);
    --shadow-xs: 0 1px 2px 0 rgb(0 0 0 / 0.05);
    --shadow-sm: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
    --shadow-md:
      0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1);
    --shadow-lg:
      0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1);
    --shadow-xl:
      0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1);
    --shadow-2xl: 0 25px 50px -12px rgb(0 0 0 / 0.25);

    --inset-shadow-2xs: inset 0 1px rgb(0 0 0 / 0.05);
    --inset-shadow-xs: inset 0 1px 1px rgb(0 0 0 / 0.05);
    --inset-shadow-sm: inset 0 2px 4px rgb(0 0 0 / 0.05);

    --drop-shadow-xs: 0 1px 1px rgb(0 0 0 / 0.05);
    --drop-shadow-sm: 0 1px 2px rgb(0 0 0 / 0.15);
    --drop-shadow-md: 0 3px 3px rgb(0 0 0 / 0.12);
    --drop-shadow-lg: 0 4px 4px rgb(0 0 0 / 0.15);
    --drop-shadow-xl: 0 9px 7px rgb(0 0 0 / 0.1);
    --drop-shadow-2xl: 0 25px 25px rgb(0 0 0 / 0.15);

    --text-shadow-2xs: 0px 1px 0px rgb(0 0 0 / 0.15);
    --text-shadow-xs: 0px 1px 1px rgb(0 0 0 / 0.2);
    --text-shadow-sm:
      0px 1px 0px rgb(0 0 0 / 0.075), 0px 1px 1px rgb(0 0 0 / 0.075),
      0px 2px 2px rgb(0 0 0 / 0.075);
    --text-shadow-md:
      0px 1px 1px rgb(0 0 0 / 0.1), 0px 1px 2px rgb(0 0 0 / 0.1),
      0px 2px 4px rgb(0 0 0 / 0.1);
    --text-shadow-lg:
      0px 1px 2px rgb(0 0 0 / 0.1), 0px 3px 2px rgb(0 0 0 / 0.1),
      0px 4px 8px rgb(0 0 0 / 0.1);

    --ease-in: cubic-bezier(0.4, 0, 1, 1);
    --ease-out: cubic-bezier(0, 0, 0.2, 1);
    --ease-in-out: cubic-bezier(0.4, 0, 0.2, 1);

    --animate-spin: spin 1s linear infinite;
    --animate-ping: ping 1s cubic-bezier(0, 0, 0.2, 1) infinite;
    --animate-pulse: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite;
    --animate-bounce: bounce 1s infinite;

    @keyframes spin {
      to {
        transform: rotate(360deg);
      }
    }

    @keyframes ping {
      75%,
      100% {
        transform: scale(2);
        opacity: 0;
      }
    }

    @keyframes pulse {
      50% {
        opacity: 0.5;
      }
    }

    @keyframes bounce {
      0%,
      100% {
        transform: translateY(-25%);
        animation-timing-function: cubic-bezier(0.8, 0, 1, 1);
      }

      50% {
        transform: none;
        animation-timing-function: cubic-bezier(0, 0, 0.2, 1);
      }
    }

    --blur-xs: 4px;
    --blur-sm: 8px;
    --blur-md: 12px;
    --blur-lg: 16px;
    --blur-xl: 24px;
    --blur-2xl: 40px;
    --blur-3xl: 64px;

    --perspective-dramatic: 100px;
    --perspective-near: 300px;
    --perspective-normal: 500px;
    --perspective-midrange: 800px;
    --perspective-distant: 1200px;

    --aspect-video: 16 / 9;

    --default-transition-duration: 150ms;
    --default-transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1);
    --default-font-family: --theme(--font-sans, initial);
    --default-font-feature-settings: --theme(
      --font-sans--font-feature-settings,
      initial
    );
    --default-font-variation-settings: --theme(
      --font-sans--font-variation-settings,
      initial
    );
    --default-mono-font-family: --theme(--font-mono, initial);
    --default-mono-font-feature-settings: --theme(
      --font-mono--font-feature-settings,
      initial
    );
    --default-mono-font-variation-settings: --theme(
      --font-mono--font-variation-settings,
      initial
    );
  }

  /* Deprecated */
  @theme default inline reference {
    --blur: 8px;
    --shadow: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
    --shadow-inner: inset 0 2px 4px 0 rgb(0 0 0 / 0.05);
    --drop-shadow: 0 1px 2px rgb(0 0 0 / 0.1), 0 1px 1px rgb(0 0 0 / 0.06);
    --radius: 0.25rem;
    --max-width-prose: 65ch;
  }
}

@layer base {
  /*
  1. Prevent padding and border from affecting element width. (https://github.com/mozdevs/cssremedy/issues/4)
  2. Remove default margins and padding
  3. Reset all borders.
*/

  *,
  ::after,
  ::before,
  ::backdrop,
  ::file-selector-button {
    box-sizing: border-box; /* 1 */
    margin: 0; /* 2 */
    padding: 0; /* 2 */
    border: 0 solid; /* 3 */
  }

  /*
  1. Use a consistent sensible line-height in all browsers.
  2. Prevent adjustments of font size after orientation changes in iOS.
  3. Use a more readable tab size.
  4. Use the user's configured \`sans\` font-family by default.
  5. Use the user's configured \`sans\` font-feature-settings by default.
  6. Use the user's configured \`sans\` font-variation-settings by default.
  7. Disable tap highlights on iOS.
*/

  html,
  :host {
    line-height: 1.5; /* 1 */
    -webkit-text-size-adjust: 100%; /* 2 */
    tab-size: 4; /* 3 */
    font-family: --theme(
      --default-font-family,
      ui-sans-serif,
      system-ui,
      sans-serif,
      "Apple Color Emoji",
      "Segoe UI Emoji",
      "Segoe UI Symbol",
      "Noto Color Emoji"
    ); /* 4 */
    font-feature-settings: --theme(
      --default-font-feature-settings,
      normal
    ); /* 5 */
    font-variation-settings: --theme(
      --default-font-variation-settings,
      normal
    ); /* 6 */
    -webkit-tap-highlight-color: transparent; /* 7 */
  }

  /*
  1. Add the correct height in Firefox.
  2. Correct the inheritance of border color in Firefox. (https://bugzilla.mozilla.org/show_bug.cgi?id=190655)
  3. Reset the default border style to a 1px solid border.
*/

  hr {
    height: 0; /* 1 */
    color: inherit; /* 2 */
    border-top-width: 1px; /* 3 */
  }

  /*
  Add the correct text decoration in Chrome, Edge, and Safari.
*/

  abbr:where([title]) {
    -webkit-text-decoration: underline dotted;
    text-decoration: underline dotted;
  }

  /*
  Remove the default font size and weight for headings.
*/

  h1,
  h2,
  h3,
  h4,
  h5,
  h6 {
    font-size: inherit;
    font-weight: inherit;
  }

  /*
  Reset links to optimize for opt-in styling instead of opt-out.
*/

  a {
    color: inherit;
    -webkit-text-decoration: inherit;
    text-decoration: inherit;
  }

  /*
  Add the correct font weight in Edge and Safari.
*/

  b,
  strong {
    font-weight: bolder;
  }

  /*
  1. Use the user's configured \`mono\` font-family by default.
  2. Use the user's configured \`mono\` font-feature-settings by default.
  3. Use the user's configured \`mono\` font-variation-settings by default.
  4. Correct the odd \`em\` font sizing in all browsers.
*/

  code,
  kbd,
  samp,
  pre {
    font-family: --theme(
      --default-mono-font-family,
      ui-monospace,
      SFMono-Regular,
      Menlo,
      Monaco,
      Consolas,
      "Liberation Mono",
      "Courier New",
      monospace
    ); /* 1 */
    font-feature-settings: --theme(
      --default-mono-font-feature-settings,
      normal
    ); /* 2 */
    font-variation-settings: --theme(
      --default-mono-font-variation-settings,
      normal
    ); /* 3 */
    font-size: 1em; /* 4 */
  }

  /*
  Add the correct font size in all browsers.
*/

  small {
    font-size: 80%;
  }

  /*
  Prevent \`sub\` and \`sup\` elements from affecting the line height in all browsers.
*/

  sub,
  sup {
    font-size: 75%;
    line-height: 0;
    position: relative;
    vertical-align: baseline;
  }

  sub {
    bottom: -0.25em;
  }

  sup {
    top: -0.5em;
  }

  /*
  1. Remove text indentation from table contents in Chrome and Safari. (https://bugs.chromium.org/p/chromium/issues/detail?id=999088, https://bugs.webkit.org/show_bug.cgi?id=201297)
  2. Correct table border color inheritance in all Chrome and Safari. (https://bugs.chromium.org/p/chromium/issues/detail?id=935729, https://bugs.webkit.org/show_bug.cgi?id=195016)
  3. Remove gaps between table borders by default.
*/

  table {
    text-indent: 0; /* 1 */
    border-color: inherit; /* 2 */
    border-collapse: collapse; /* 3 */
  }

  /*
  Use the modern Firefox focus style for all focusable elements.
*/

  :-moz-focusring {
    outline: auto;
  }

  /*
  Add the correct vertical alignment in Chrome and Firefox.
*/

  progress {
    vertical-align: baseline;
  }

  /*
  Add the correct display in Chrome and Safari.
*/

  summary {
    display: list-item;
  }

  /*
  Make lists unstyled by default.
*/

  ol,
  ul,
  menu {
    list-style: none;
  }

  /*
  1. Make replaced elements \`display: block\` by default. (https://github.com/mozdevs/cssremedy/issues/14)
  2. Add \`vertical-align: middle\` to align replaced elements more sensibly by default. (https://github.com/jensimmons/cssremedy/issues/14#issuecomment-634934210)
      This can trigger a poorly considered lint error in some tools but is included by design.
*/

  img,
  svg,
  video,
  canvas,
  audio,
  iframe,
  embed,
  object {
    display: block; /* 1 */
    vertical-align: middle; /* 2 */
  }

  /*
  Constrain images and videos to the parent width and preserve their intrinsic aspect ratio. (https://github.com/mozdevs/cssremedy/issues/14)
*/

  img,
  video {
    max-width: 100%;
    height: auto;
  }

  /*
  1. Inherit font styles in all browsers.
  2. Remove border radius in all browsers.
  3. Remove background color in all browsers.
  4. Ensure consistent opacity for disabled states in all browsers.
*/

  button,
  input,
  select,
  optgroup,
  textarea,
  ::file-selector-button {
    font: inherit; /* 1 */
    font-feature-settings: inherit; /* 1 */
    font-variation-settings: inherit; /* 1 */
    letter-spacing: inherit; /* 1 */
    color: inherit; /* 1 */
    border-radius: 0; /* 2 */
    background-color: transparent; /* 3 */
    opacity: 1; /* 4 */
  }

  /*
  Restore default font weight.
*/

  :where(select:is([multiple], [size])) optgroup {
    font-weight: bolder;
  }

  /*
  Restore indentation.
*/

  :where(select:is([multiple], [size])) optgroup option {
    padding-inline-start: 20px;
  }

  /*
  Restore space after button.
*/

  ::file-selector-button {
    margin-inline-end: 4px;
  }

  /*
  Reset the default placeholder opacity in Firefox. (https://github.com/tailwindlabs/tailwindcss/issues/3300)
*/

  ::placeholder {
    opacity: 1;
  }

  /*
  Set the default placeholder color to a semi-transparent version of the current text color in browsers that do not
  crash when using \`color-mix(\u2026)\` with \`currentcolor\`. (https://github.com/tailwindlabs/tailwindcss/issues/17194)
*/

  @supports (not (-webkit-appearance: -apple-pay-button)) /* Not Safari */ or
    (contain-intrinsic-size: 1px) /* Safari 17+ */ {
    ::placeholder {
      color: color-mix(in oklab, currentcolor 50%, transparent);
    }
  }

  /*
  Prevent resizing textareas horizontally by default.
*/

  textarea {
    resize: vertical;
  }

  /*
  Remove the inner padding in Chrome and Safari on macOS.
*/

  ::-webkit-search-decoration {
    -webkit-appearance: none;
  }

  /*
  1. Ensure date/time inputs have the same height when empty in iOS Safari.
  2. Ensure text alignment can be changed on date/time inputs in iOS Safari.
*/

  ::-webkit-date-and-time-value {
    min-height: 1lh; /* 1 */
    text-align: inherit; /* 2 */
  }

  /*
  Prevent height from changing on date/time inputs in macOS Safari when the input is set to \`display: block\`.
*/

  ::-webkit-datetime-edit {
    display: inline-flex;
  }

  /*
  Remove excess padding from pseudo-elements in date/time inputs to ensure consistent height across browsers.
*/

  ::-webkit-datetime-edit-fields-wrapper {
    padding: 0;
  }

  ::-webkit-datetime-edit,
  ::-webkit-datetime-edit-year-field,
  ::-webkit-datetime-edit-month-field,
  ::-webkit-datetime-edit-day-field,
  ::-webkit-datetime-edit-hour-field,
  ::-webkit-datetime-edit-minute-field,
  ::-webkit-datetime-edit-second-field,
  ::-webkit-datetime-edit-millisecond-field,
  ::-webkit-datetime-edit-meridiem-field {
    padding-block: 0;
  }

  /*
  Center dropdown marker shown on inputs with paired \`<datalist>\`s in Chrome. (https://github.com/tailwindlabs/tailwindcss/issues/18499)
*/

  ::-webkit-calendar-picker-indicator {
    line-height: 1;
  }

  /*
  Remove the additional \`:invalid\` styles in Firefox. (https://github.com/mozilla/gecko-dev/blob/2f9eacd9d3d995c937b4251a5557d95d494c9be1/layout/style/res/forms.css#L728-L737)
*/

  :-moz-ui-invalid {
    box-shadow: none;
  }

  /*
  Correct the inability to style the border radius in iOS Safari.
*/

  button,
  input:where([type="button"], [type="reset"], [type="submit"]),
  ::file-selector-button {
    appearance: button;
  }

  /*
  Correct the cursor style of increment and decrement buttons in Safari.
*/

  ::-webkit-inner-spin-button,
  ::-webkit-outer-spin-button {
    height: auto;
  }

  /*
  Make elements with the HTML hidden attribute stay hidden by default.
*/

  [hidden]:where(:not([hidden="until-found"])) {
    display: none !important;
  }
}

@layer utilities {
  @tailwind utilities;
}
`,"tailwindcss/index.css":`@layer theme, base, components, utilities;

@layer theme {
  @theme default {
    --font-sans:
      ui-sans-serif, system-ui, sans-serif, "Apple Color Emoji",
      "Segoe UI Emoji", "Segoe UI Symbol", "Noto Color Emoji";
    --font-serif: ui-serif, Georgia, Cambria, "Times New Roman", Times, serif;
    --font-mono:
      ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono",
      "Courier New", monospace;

    --color-red-50: oklch(97.1% 0.013 17.38);
    --color-red-100: oklch(93.6% 0.032 17.717);
    --color-red-200: oklch(88.5% 0.062 18.334);
    --color-red-300: oklch(80.8% 0.114 19.571);
    --color-red-400: oklch(70.4% 0.191 22.216);
    --color-red-500: oklch(63.7% 0.237 25.331);
    --color-red-600: oklch(57.7% 0.245 27.325);
    --color-red-700: oklch(50.5% 0.213 27.518);
    --color-red-800: oklch(44.4% 0.177 26.899);
    --color-red-900: oklch(39.6% 0.141 25.723);
    --color-red-950: oklch(25.8% 0.092 26.042);

    --color-orange-50: oklch(98% 0.016 73.684);
    --color-orange-100: oklch(95.4% 0.038 75.164);
    --color-orange-200: oklch(90.1% 0.076 70.697);
    --color-orange-300: oklch(83.7% 0.128 66.29);
    --color-orange-400: oklch(75% 0.183 55.934);
    --color-orange-500: oklch(70.5% 0.213 47.604);
    --color-orange-600: oklch(64.6% 0.222 41.116);
    --color-orange-700: oklch(55.3% 0.195 38.402);
    --color-orange-800: oklch(47% 0.157 37.304);
    --color-orange-900: oklch(40.8% 0.123 38.172);
    --color-orange-950: oklch(26.6% 0.079 36.259);

    --color-amber-50: oklch(98.7% 0.022 95.277);
    --color-amber-100: oklch(96.2% 0.059 95.617);
    --color-amber-200: oklch(92.4% 0.12 95.746);
    --color-amber-300: oklch(87.9% 0.169 91.605);
    --color-amber-400: oklch(82.8% 0.189 84.429);
    --color-amber-500: oklch(76.9% 0.188 70.08);
    --color-amber-600: oklch(66.6% 0.179 58.318);
    --color-amber-700: oklch(55.5% 0.163 48.998);
    --color-amber-800: oklch(47.3% 0.137 46.201);
    --color-amber-900: oklch(41.4% 0.112 45.904);
    --color-amber-950: oklch(27.9% 0.077 45.635);

    --color-yellow-50: oklch(98.7% 0.026 102.212);
    --color-yellow-100: oklch(97.3% 0.071 103.193);
    --color-yellow-200: oklch(94.5% 0.129 101.54);
    --color-yellow-300: oklch(90.5% 0.182 98.111);
    --color-yellow-400: oklch(85.2% 0.199 91.936);
    --color-yellow-500: oklch(79.5% 0.184 86.047);
    --color-yellow-600: oklch(68.1% 0.162 75.834);
    --color-yellow-700: oklch(55.4% 0.135 66.442);
    --color-yellow-800: oklch(47.6% 0.114 61.907);
    --color-yellow-900: oklch(42.1% 0.095 57.708);
    --color-yellow-950: oklch(28.6% 0.066 53.813);

    --color-lime-50: oklch(98.6% 0.031 120.757);
    --color-lime-100: oklch(96.7% 0.067 122.328);
    --color-lime-200: oklch(93.8% 0.127 124.321);
    --color-lime-300: oklch(89.7% 0.196 126.665);
    --color-lime-400: oklch(84.1% 0.238 128.85);
    --color-lime-500: oklch(76.8% 0.233 130.85);
    --color-lime-600: oklch(64.8% 0.2 131.684);
    --color-lime-700: oklch(53.2% 0.157 131.589);
    --color-lime-800: oklch(45.3% 0.124 130.933);
    --color-lime-900: oklch(40.5% 0.101 131.063);
    --color-lime-950: oklch(27.4% 0.072 132.109);

    --color-green-50: oklch(98.2% 0.018 155.826);
    --color-green-100: oklch(96.2% 0.044 156.743);
    --color-green-200: oklch(92.5% 0.084 155.995);
    --color-green-300: oklch(87.1% 0.15 154.449);
    --color-green-400: oklch(79.2% 0.209 151.711);
    --color-green-500: oklch(72.3% 0.219 149.579);
    --color-green-600: oklch(62.7% 0.194 149.214);
    --color-green-700: oklch(52.7% 0.154 150.069);
    --color-green-800: oklch(44.8% 0.119 151.328);
    --color-green-900: oklch(39.3% 0.095 152.535);
    --color-green-950: oklch(26.6% 0.065 152.934);

    --color-emerald-50: oklch(97.9% 0.021 166.113);
    --color-emerald-100: oklch(95% 0.052 163.051);
    --color-emerald-200: oklch(90.5% 0.093 164.15);
    --color-emerald-300: oklch(84.5% 0.143 164.978);
    --color-emerald-400: oklch(76.5% 0.177 163.223);
    --color-emerald-500: oklch(69.6% 0.17 162.48);
    --color-emerald-600: oklch(59.6% 0.145 163.225);
    --color-emerald-700: oklch(50.8% 0.118 165.612);
    --color-emerald-800: oklch(43.2% 0.095 166.913);
    --color-emerald-900: oklch(37.8% 0.077 168.94);
    --color-emerald-950: oklch(26.2% 0.051 172.552);

    --color-teal-50: oklch(98.4% 0.014 180.72);
    --color-teal-100: oklch(95.3% 0.051 180.801);
    --color-teal-200: oklch(91% 0.096 180.426);
    --color-teal-300: oklch(85.5% 0.138 181.071);
    --color-teal-400: oklch(77.7% 0.152 181.912);
    --color-teal-500: oklch(70.4% 0.14 182.503);
    --color-teal-600: oklch(60% 0.118 184.704);
    --color-teal-700: oklch(51.1% 0.096 186.391);
    --color-teal-800: oklch(43.7% 0.078 188.216);
    --color-teal-900: oklch(38.6% 0.063 188.416);
    --color-teal-950: oklch(27.7% 0.046 192.524);

    --color-cyan-50: oklch(98.4% 0.019 200.873);
    --color-cyan-100: oklch(95.6% 0.045 203.388);
    --color-cyan-200: oklch(91.7% 0.08 205.041);
    --color-cyan-300: oklch(86.5% 0.127 207.078);
    --color-cyan-400: oklch(78.9% 0.154 211.53);
    --color-cyan-500: oklch(71.5% 0.143 215.221);
    --color-cyan-600: oklch(60.9% 0.126 221.723);
    --color-cyan-700: oklch(52% 0.105 223.128);
    --color-cyan-800: oklch(45% 0.085 224.283);
    --color-cyan-900: oklch(39.8% 0.07 227.392);
    --color-cyan-950: oklch(30.2% 0.056 229.695);

    --color-sky-50: oklch(97.7% 0.013 236.62);
    --color-sky-100: oklch(95.1% 0.026 236.824);
    --color-sky-200: oklch(90.1% 0.058 230.902);
    --color-sky-300: oklch(82.8% 0.111 230.318);
    --color-sky-400: oklch(74.6% 0.16 232.661);
    --color-sky-500: oklch(68.5% 0.169 237.323);
    --color-sky-600: oklch(58.8% 0.158 241.966);
    --color-sky-700: oklch(50% 0.134 242.749);
    --color-sky-800: oklch(44.3% 0.11 240.79);
    --color-sky-900: oklch(39.1% 0.09 240.876);
    --color-sky-950: oklch(29.3% 0.066 243.157);

    --color-blue-50: oklch(97% 0.014 254.604);
    --color-blue-100: oklch(93.2% 0.032 255.585);
    --color-blue-200: oklch(88.2% 0.059 254.128);
    --color-blue-300: oklch(80.9% 0.105 251.813);
    --color-blue-400: oklch(70.7% 0.165 254.624);
    --color-blue-500: oklch(62.3% 0.214 259.815);
    --color-blue-600: oklch(54.6% 0.245 262.881);
    --color-blue-700: oklch(48.8% 0.243 264.376);
    --color-blue-800: oklch(42.4% 0.199 265.638);
    --color-blue-900: oklch(37.9% 0.146 265.522);
    --color-blue-950: oklch(28.2% 0.091 267.935);

    --color-indigo-50: oklch(96.2% 0.018 272.314);
    --color-indigo-100: oklch(93% 0.034 272.788);
    --color-indigo-200: oklch(87% 0.065 274.039);
    --color-indigo-300: oklch(78.5% 0.115 274.713);
    --color-indigo-400: oklch(67.3% 0.182 276.935);
    --color-indigo-500: oklch(58.5% 0.233 277.117);
    --color-indigo-600: oklch(51.1% 0.262 276.966);
    --color-indigo-700: oklch(45.7% 0.24 277.023);
    --color-indigo-800: oklch(39.8% 0.195 277.366);
    --color-indigo-900: oklch(35.9% 0.144 278.697);
    --color-indigo-950: oklch(25.7% 0.09 281.288);

    --color-violet-50: oklch(96.9% 0.016 293.756);
    --color-violet-100: oklch(94.3% 0.029 294.588);
    --color-violet-200: oklch(89.4% 0.057 293.283);
    --color-violet-300: oklch(81.1% 0.111 293.571);
    --color-violet-400: oklch(70.2% 0.183 293.541);
    --color-violet-500: oklch(60.6% 0.25 292.717);
    --color-violet-600: oklch(54.1% 0.281 293.009);
    --color-violet-700: oklch(49.1% 0.27 292.581);
    --color-violet-800: oklch(43.2% 0.232 292.759);
    --color-violet-900: oklch(38% 0.189 293.745);
    --color-violet-950: oklch(28.3% 0.141 291.089);

    --color-purple-50: oklch(97.7% 0.014 308.299);
    --color-purple-100: oklch(94.6% 0.033 307.174);
    --color-purple-200: oklch(90.2% 0.063 306.703);
    --color-purple-300: oklch(82.7% 0.119 306.383);
    --color-purple-400: oklch(71.4% 0.203 305.504);
    --color-purple-500: oklch(62.7% 0.265 303.9);
    --color-purple-600: oklch(55.8% 0.288 302.321);
    --color-purple-700: oklch(49.6% 0.265 301.924);
    --color-purple-800: oklch(43.8% 0.218 303.724);
    --color-purple-900: oklch(38.1% 0.176 304.987);
    --color-purple-950: oklch(29.1% 0.149 302.717);

    --color-fuchsia-50: oklch(97.7% 0.017 320.058);
    --color-fuchsia-100: oklch(95.2% 0.037 318.852);
    --color-fuchsia-200: oklch(90.3% 0.076 319.62);
    --color-fuchsia-300: oklch(83.3% 0.145 321.434);
    --color-fuchsia-400: oklch(74% 0.238 322.16);
    --color-fuchsia-500: oklch(66.7% 0.295 322.15);
    --color-fuchsia-600: oklch(59.1% 0.293 322.896);
    --color-fuchsia-700: oklch(51.8% 0.253 323.949);
    --color-fuchsia-800: oklch(45.2% 0.211 324.591);
    --color-fuchsia-900: oklch(40.1% 0.17 325.612);
    --color-fuchsia-950: oklch(29.3% 0.136 325.661);

    --color-pink-50: oklch(97.1% 0.014 343.198);
    --color-pink-100: oklch(94.8% 0.028 342.258);
    --color-pink-200: oklch(89.9% 0.061 343.231);
    --color-pink-300: oklch(82.3% 0.12 346.018);
    --color-pink-400: oklch(71.8% 0.202 349.761);
    --color-pink-500: oklch(65.6% 0.241 354.308);
    --color-pink-600: oklch(59.2% 0.249 0.584);
    --color-pink-700: oklch(52.5% 0.223 3.958);
    --color-pink-800: oklch(45.9% 0.187 3.815);
    --color-pink-900: oklch(40.8% 0.153 2.432);
    --color-pink-950: oklch(28.4% 0.109 3.907);

    --color-rose-50: oklch(96.9% 0.015 12.422);
    --color-rose-100: oklch(94.1% 0.03 12.58);
    --color-rose-200: oklch(89.2% 0.058 10.001);
    --color-rose-300: oklch(81% 0.117 11.638);
    --color-rose-400: oklch(71.2% 0.194 13.428);
    --color-rose-500: oklch(64.5% 0.246 16.439);
    --color-rose-600: oklch(58.6% 0.253 17.585);
    --color-rose-700: oklch(51.4% 0.222 16.935);
    --color-rose-800: oklch(45.5% 0.188 13.697);
    --color-rose-900: oklch(41% 0.159 10.272);
    --color-rose-950: oklch(27.1% 0.105 12.094);

    --color-slate-50: oklch(98.4% 0.003 247.858);
    --color-slate-100: oklch(96.8% 0.007 247.896);
    --color-slate-200: oklch(92.9% 0.013 255.508);
    --color-slate-300: oklch(86.9% 0.022 252.894);
    --color-slate-400: oklch(70.4% 0.04 256.788);
    --color-slate-500: oklch(55.4% 0.046 257.417);
    --color-slate-600: oklch(44.6% 0.043 257.281);
    --color-slate-700: oklch(37.2% 0.044 257.287);
    --color-slate-800: oklch(27.9% 0.041 260.031);
    --color-slate-900: oklch(20.8% 0.042 265.755);
    --color-slate-950: oklch(12.9% 0.042 264.695);

    --color-gray-50: oklch(98.5% 0.002 247.839);
    --color-gray-100: oklch(96.7% 0.003 264.542);
    --color-gray-200: oklch(92.8% 0.006 264.531);
    --color-gray-300: oklch(87.2% 0.01 258.338);
    --color-gray-400: oklch(70.7% 0.022 261.325);
    --color-gray-500: oklch(55.1% 0.027 264.364);
    --color-gray-600: oklch(44.6% 0.03 256.802);
    --color-gray-700: oklch(37.3% 0.034 259.733);
    --color-gray-800: oklch(27.8% 0.033 256.848);
    --color-gray-900: oklch(21% 0.034 264.665);
    --color-gray-950: oklch(13% 0.028 261.692);

    --color-zinc-50: oklch(98.5% 0 0);
    --color-zinc-100: oklch(96.7% 0.001 286.375);
    --color-zinc-200: oklch(92% 0.004 286.32);
    --color-zinc-300: oklch(87.1% 0.006 286.286);
    --color-zinc-400: oklch(70.5% 0.015 286.067);
    --color-zinc-500: oklch(55.2% 0.016 285.938);
    --color-zinc-600: oklch(44.2% 0.017 285.786);
    --color-zinc-700: oklch(37% 0.013 285.805);
    --color-zinc-800: oklch(27.4% 0.006 286.033);
    --color-zinc-900: oklch(21% 0.006 285.885);
    --color-zinc-950: oklch(14.1% 0.005 285.823);

    --color-neutral-50: oklch(98.5% 0 0);
    --color-neutral-100: oklch(97% 0 0);
    --color-neutral-200: oklch(92.2% 0 0);
    --color-neutral-300: oklch(87% 0 0);
    --color-neutral-400: oklch(70.8% 0 0);
    --color-neutral-500: oklch(55.6% 0 0);
    --color-neutral-600: oklch(43.9% 0 0);
    --color-neutral-700: oklch(37.1% 0 0);
    --color-neutral-800: oklch(26.9% 0 0);
    --color-neutral-900: oklch(20.5% 0 0);
    --color-neutral-950: oklch(14.5% 0 0);

    --color-stone-50: oklch(98.5% 0.001 106.423);
    --color-stone-100: oklch(97% 0.001 106.424);
    --color-stone-200: oklch(92.3% 0.003 48.717);
    --color-stone-300: oklch(86.9% 0.005 56.366);
    --color-stone-400: oklch(70.9% 0.01 56.259);
    --color-stone-500: oklch(55.3% 0.013 58.071);
    --color-stone-600: oklch(44.4% 0.011 73.639);
    --color-stone-700: oklch(37.4% 0.01 67.558);
    --color-stone-800: oklch(26.8% 0.007 34.298);
    --color-stone-900: oklch(21.6% 0.006 56.043);
    --color-stone-950: oklch(14.7% 0.004 49.25);

    --color-black: #000;
    --color-white: #fff;

    --spacing: 0.25rem;

    --breakpoint-sm: 40rem;
    --breakpoint-md: 48rem;
    --breakpoint-lg: 64rem;
    --breakpoint-xl: 80rem;
    --breakpoint-2xl: 96rem;

    --container-3xs: 16rem;
    --container-2xs: 18rem;
    --container-xs: 20rem;
    --container-sm: 24rem;
    --container-md: 28rem;
    --container-lg: 32rem;
    --container-xl: 36rem;
    --container-2xl: 42rem;
    --container-3xl: 48rem;
    --container-4xl: 56rem;
    --container-5xl: 64rem;
    --container-6xl: 72rem;
    --container-7xl: 80rem;

    --text-xs: 0.75rem;
    --text-xs--line-height: calc(1 / 0.75);
    --text-sm: 0.875rem;
    --text-sm--line-height: calc(1.25 / 0.875);
    --text-base: 1rem;
    --text-base--line-height: calc(1.5 / 1);
    --text-lg: 1.125rem;
    --text-lg--line-height: calc(1.75 / 1.125);
    --text-xl: 1.25rem;
    --text-xl--line-height: calc(1.75 / 1.25);
    --text-2xl: 1.5rem;
    --text-2xl--line-height: calc(2 / 1.5);
    --text-3xl: 1.875rem;
    --text-3xl--line-height: calc(2.25 / 1.875);
    --text-4xl: 2.25rem;
    --text-4xl--line-height: calc(2.5 / 2.25);
    --text-5xl: 3rem;
    --text-5xl--line-height: 1;
    --text-6xl: 3.75rem;
    --text-6xl--line-height: 1;
    --text-7xl: 4.5rem;
    --text-7xl--line-height: 1;
    --text-8xl: 6rem;
    --text-8xl--line-height: 1;
    --text-9xl: 8rem;
    --text-9xl--line-height: 1;

    --font-weight-thin: 100;
    --font-weight-extralight: 200;
    --font-weight-light: 300;
    --font-weight-normal: 400;
    --font-weight-medium: 500;
    --font-weight-semibold: 600;
    --font-weight-bold: 700;
    --font-weight-extrabold: 800;
    --font-weight-black: 900;

    --tracking-tighter: -0.05em;
    --tracking-tight: -0.025em;
    --tracking-normal: 0em;
    --tracking-wide: 0.025em;
    --tracking-wider: 0.05em;
    --tracking-widest: 0.1em;

    --leading-tight: 1.25;
    --leading-snug: 1.375;
    --leading-normal: 1.5;
    --leading-relaxed: 1.625;
    --leading-loose: 2;

    --radius-xs: 0.125rem;
    --radius-sm: 0.25rem;
    --radius-md: 0.375rem;
    --radius-lg: 0.5rem;
    --radius-xl: 0.75rem;
    --radius-2xl: 1rem;
    --radius-3xl: 1.5rem;
    --radius-4xl: 2rem;

    --shadow-2xs: 0 1px rgb(0 0 0 / 0.05);
    --shadow-xs: 0 1px 2px 0 rgb(0 0 0 / 0.05);
    --shadow-sm: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
    --shadow-md:
      0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1);
    --shadow-lg:
      0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1);
    --shadow-xl:
      0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1);
    --shadow-2xl: 0 25px 50px -12px rgb(0 0 0 / 0.25);

    --inset-shadow-2xs: inset 0 1px rgb(0 0 0 / 0.05);
    --inset-shadow-xs: inset 0 1px 1px rgb(0 0 0 / 0.05);
    --inset-shadow-sm: inset 0 2px 4px rgb(0 0 0 / 0.05);

    --drop-shadow-xs: 0 1px 1px rgb(0 0 0 / 0.05);
    --drop-shadow-sm: 0 1px 2px rgb(0 0 0 / 0.15);
    --drop-shadow-md: 0 3px 3px rgb(0 0 0 / 0.12);
    --drop-shadow-lg: 0 4px 4px rgb(0 0 0 / 0.15);
    --drop-shadow-xl: 0 9px 7px rgb(0 0 0 / 0.1);
    --drop-shadow-2xl: 0 25px 25px rgb(0 0 0 / 0.15);

    --text-shadow-2xs: 0px 1px 0px rgb(0 0 0 / 0.15);
    --text-shadow-xs: 0px 1px 1px rgb(0 0 0 / 0.2);
    --text-shadow-sm:
      0px 1px 0px rgb(0 0 0 / 0.075), 0px 1px 1px rgb(0 0 0 / 0.075),
      0px 2px 2px rgb(0 0 0 / 0.075);
    --text-shadow-md:
      0px 1px 1px rgb(0 0 0 / 0.1), 0px 1px 2px rgb(0 0 0 / 0.1),
      0px 2px 4px rgb(0 0 0 / 0.1);
    --text-shadow-lg:
      0px 1px 2px rgb(0 0 0 / 0.1), 0px 3px 2px rgb(0 0 0 / 0.1),
      0px 4px 8px rgb(0 0 0 / 0.1);

    --ease-in: cubic-bezier(0.4, 0, 1, 1);
    --ease-out: cubic-bezier(0, 0, 0.2, 1);
    --ease-in-out: cubic-bezier(0.4, 0, 0.2, 1);

    --animate-spin: spin 1s linear infinite;
    --animate-ping: ping 1s cubic-bezier(0, 0, 0.2, 1) infinite;
    --animate-pulse: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite;
    --animate-bounce: bounce 1s infinite;

    @keyframes spin {
      to {
        transform: rotate(360deg);
      }
    }

    @keyframes ping {
      75%,
      100% {
        transform: scale(2);
        opacity: 0;
      }
    }

    @keyframes pulse {
      50% {
        opacity: 0.5;
      }
    }

    @keyframes bounce {
      0%,
      100% {
        transform: translateY(-25%);
        animation-timing-function: cubic-bezier(0.8, 0, 1, 1);
      }

      50% {
        transform: none;
        animation-timing-function: cubic-bezier(0, 0, 0.2, 1);
      }
    }

    --blur-xs: 4px;
    --blur-sm: 8px;
    --blur-md: 12px;
    --blur-lg: 16px;
    --blur-xl: 24px;
    --blur-2xl: 40px;
    --blur-3xl: 64px;

    --perspective-dramatic: 100px;
    --perspective-near: 300px;
    --perspective-normal: 500px;
    --perspective-midrange: 800px;
    --perspective-distant: 1200px;

    --aspect-video: 16 / 9;

    --default-transition-duration: 150ms;
    --default-transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1);
    --default-font-family: --theme(--font-sans, initial);
    --default-font-feature-settings: --theme(
      --font-sans--font-feature-settings,
      initial
    );
    --default-font-variation-settings: --theme(
      --font-sans--font-variation-settings,
      initial
    );
    --default-mono-font-family: --theme(--font-mono, initial);
    --default-mono-font-feature-settings: --theme(
      --font-mono--font-feature-settings,
      initial
    );
    --default-mono-font-variation-settings: --theme(
      --font-mono--font-variation-settings,
      initial
    );
  }

  /* Deprecated */
  @theme default inline reference {
    --blur: 8px;
    --shadow: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
    --shadow-inner: inset 0 2px 4px 0 rgb(0 0 0 / 0.05);
    --drop-shadow: 0 1px 2px rgb(0 0 0 / 0.1), 0 1px 1px rgb(0 0 0 / 0.06);
    --radius: 0.25rem;
    --max-width-prose: 65ch;
  }
}

@layer base {
  /*
  1. Prevent padding and border from affecting element width. (https://github.com/mozdevs/cssremedy/issues/4)
  2. Remove default margins and padding
  3. Reset all borders.
*/

  *,
  ::after,
  ::before,
  ::backdrop,
  ::file-selector-button {
    box-sizing: border-box; /* 1 */
    margin: 0; /* 2 */
    padding: 0; /* 2 */
    border: 0 solid; /* 3 */
  }

  /*
  1. Use a consistent sensible line-height in all browsers.
  2. Prevent adjustments of font size after orientation changes in iOS.
  3. Use a more readable tab size.
  4. Use the user's configured \`sans\` font-family by default.
  5. Use the user's configured \`sans\` font-feature-settings by default.
  6. Use the user's configured \`sans\` font-variation-settings by default.
  7. Disable tap highlights on iOS.
*/

  html,
  :host {
    line-height: 1.5; /* 1 */
    -webkit-text-size-adjust: 100%; /* 2 */
    tab-size: 4; /* 3 */
    font-family: --theme(
      --default-font-family,
      ui-sans-serif,
      system-ui,
      sans-serif,
      "Apple Color Emoji",
      "Segoe UI Emoji",
      "Segoe UI Symbol",
      "Noto Color Emoji"
    ); /* 4 */
    font-feature-settings: --theme(
      --default-font-feature-settings,
      normal
    ); /* 5 */
    font-variation-settings: --theme(
      --default-font-variation-settings,
      normal
    ); /* 6 */
    -webkit-tap-highlight-color: transparent; /* 7 */
  }

  /*
  1. Add the correct height in Firefox.
  2. Correct the inheritance of border color in Firefox. (https://bugzilla.mozilla.org/show_bug.cgi?id=190655)
  3. Reset the default border style to a 1px solid border.
*/

  hr {
    height: 0; /* 1 */
    color: inherit; /* 2 */
    border-top-width: 1px; /* 3 */
  }

  /*
  Add the correct text decoration in Chrome, Edge, and Safari.
*/

  abbr:where([title]) {
    -webkit-text-decoration: underline dotted;
    text-decoration: underline dotted;
  }

  /*
  Remove the default font size and weight for headings.
*/

  h1,
  h2,
  h3,
  h4,
  h5,
  h6 {
    font-size: inherit;
    font-weight: inherit;
  }

  /*
  Reset links to optimize for opt-in styling instead of opt-out.
*/

  a {
    color: inherit;
    -webkit-text-decoration: inherit;
    text-decoration: inherit;
  }

  /*
  Add the correct font weight in Edge and Safari.
*/

  b,
  strong {
    font-weight: bolder;
  }

  /*
  1. Use the user's configured \`mono\` font-family by default.
  2. Use the user's configured \`mono\` font-feature-settings by default.
  3. Use the user's configured \`mono\` font-variation-settings by default.
  4. Correct the odd \`em\` font sizing in all browsers.
*/

  code,
  kbd,
  samp,
  pre {
    font-family: --theme(
      --default-mono-font-family,
      ui-monospace,
      SFMono-Regular,
      Menlo,
      Monaco,
      Consolas,
      "Liberation Mono",
      "Courier New",
      monospace
    ); /* 1 */
    font-feature-settings: --theme(
      --default-mono-font-feature-settings,
      normal
    ); /* 2 */
    font-variation-settings: --theme(
      --default-mono-font-variation-settings,
      normal
    ); /* 3 */
    font-size: 1em; /* 4 */
  }

  /*
  Add the correct font size in all browsers.
*/

  small {
    font-size: 80%;
  }

  /*
  Prevent \`sub\` and \`sup\` elements from affecting the line height in all browsers.
*/

  sub,
  sup {
    font-size: 75%;
    line-height: 0;
    position: relative;
    vertical-align: baseline;
  }

  sub {
    bottom: -0.25em;
  }

  sup {
    top: -0.5em;
  }

  /*
  1. Remove text indentation from table contents in Chrome and Safari. (https://bugs.chromium.org/p/chromium/issues/detail?id=999088, https://bugs.webkit.org/show_bug.cgi?id=201297)
  2. Correct table border color inheritance in all Chrome and Safari. (https://bugs.chromium.org/p/chromium/issues/detail?id=935729, https://bugs.webkit.org/show_bug.cgi?id=195016)
  3. Remove gaps between table borders by default.
*/

  table {
    text-indent: 0; /* 1 */
    border-color: inherit; /* 2 */
    border-collapse: collapse; /* 3 */
  }

  /*
  Use the modern Firefox focus style for all focusable elements.
*/

  :-moz-focusring {
    outline: auto;
  }

  /*
  Add the correct vertical alignment in Chrome and Firefox.
*/

  progress {
    vertical-align: baseline;
  }

  /*
  Add the correct display in Chrome and Safari.
*/

  summary {
    display: list-item;
  }

  /*
  Make lists unstyled by default.
*/

  ol,
  ul,
  menu {
    list-style: none;
  }

  /*
  1. Make replaced elements \`display: block\` by default. (https://github.com/mozdevs/cssremedy/issues/14)
  2. Add \`vertical-align: middle\` to align replaced elements more sensibly by default. (https://github.com/jensimmons/cssremedy/issues/14#issuecomment-634934210)
      This can trigger a poorly considered lint error in some tools but is included by design.
*/

  img,
  svg,
  video,
  canvas,
  audio,
  iframe,
  embed,
  object {
    display: block; /* 1 */
    vertical-align: middle; /* 2 */
  }

  /*
  Constrain images and videos to the parent width and preserve their intrinsic aspect ratio. (https://github.com/mozdevs/cssremedy/issues/14)
*/

  img,
  video {
    max-width: 100%;
    height: auto;
  }

  /*
  1. Inherit font styles in all browsers.
  2. Remove border radius in all browsers.
  3. Remove background color in all browsers.
  4. Ensure consistent opacity for disabled states in all browsers.
*/

  button,
  input,
  select,
  optgroup,
  textarea,
  ::file-selector-button {
    font: inherit; /* 1 */
    font-feature-settings: inherit; /* 1 */
    font-variation-settings: inherit; /* 1 */
    letter-spacing: inherit; /* 1 */
    color: inherit; /* 1 */
    border-radius: 0; /* 2 */
    background-color: transparent; /* 3 */
    opacity: 1; /* 4 */
  }

  /*
  Restore default font weight.
*/

  :where(select:is([multiple], [size])) optgroup {
    font-weight: bolder;
  }

  /*
  Restore indentation.
*/

  :where(select:is([multiple], [size])) optgroup option {
    padding-inline-start: 20px;
  }

  /*
  Restore space after button.
*/

  ::file-selector-button {
    margin-inline-end: 4px;
  }

  /*
  Reset the default placeholder opacity in Firefox. (https://github.com/tailwindlabs/tailwindcss/issues/3300)
*/

  ::placeholder {
    opacity: 1;
  }

  /*
  Set the default placeholder color to a semi-transparent version of the current text color in browsers that do not
  crash when using \`color-mix(\u2026)\` with \`currentcolor\`. (https://github.com/tailwindlabs/tailwindcss/issues/17194)
*/

  @supports (not (-webkit-appearance: -apple-pay-button)) /* Not Safari */ or
    (contain-intrinsic-size: 1px) /* Safari 17+ */ {
    ::placeholder {
      color: color-mix(in oklab, currentcolor 50%, transparent);
    }
  }

  /*
  Prevent resizing textareas horizontally by default.
*/

  textarea {
    resize: vertical;
  }

  /*
  Remove the inner padding in Chrome and Safari on macOS.
*/

  ::-webkit-search-decoration {
    -webkit-appearance: none;
  }

  /*
  1. Ensure date/time inputs have the same height when empty in iOS Safari.
  2. Ensure text alignment can be changed on date/time inputs in iOS Safari.
*/

  ::-webkit-date-and-time-value {
    min-height: 1lh; /* 1 */
    text-align: inherit; /* 2 */
  }

  /*
  Prevent height from changing on date/time inputs in macOS Safari when the input is set to \`display: block\`.
*/

  ::-webkit-datetime-edit {
    display: inline-flex;
  }

  /*
  Remove excess padding from pseudo-elements in date/time inputs to ensure consistent height across browsers.
*/

  ::-webkit-datetime-edit-fields-wrapper {
    padding: 0;
  }

  ::-webkit-datetime-edit,
  ::-webkit-datetime-edit-year-field,
  ::-webkit-datetime-edit-month-field,
  ::-webkit-datetime-edit-day-field,
  ::-webkit-datetime-edit-hour-field,
  ::-webkit-datetime-edit-minute-field,
  ::-webkit-datetime-edit-second-field,
  ::-webkit-datetime-edit-millisecond-field,
  ::-webkit-datetime-edit-meridiem-field {
    padding-block: 0;
  }

  /*
  Center dropdown marker shown on inputs with paired \`<datalist>\`s in Chrome. (https://github.com/tailwindlabs/tailwindcss/issues/18499)
*/

  ::-webkit-calendar-picker-indicator {
    line-height: 1;
  }

  /*
  Remove the additional \`:invalid\` styles in Firefox. (https://github.com/mozilla/gecko-dev/blob/2f9eacd9d3d995c937b4251a5557d95d494c9be1/layout/style/res/forms.css#L728-L737)
*/

  :-moz-ui-invalid {
    box-shadow: none;
  }

  /*
  Correct the inability to style the border radius in iOS Safari.
*/

  button,
  input:where([type="button"], [type="reset"], [type="submit"]),
  ::file-selector-button {
    appearance: button;
  }

  /*
  Correct the cursor style of increment and decrement buttons in Safari.
*/

  ::-webkit-inner-spin-button,
  ::-webkit-outer-spin-button {
    height: auto;
  }

  /*
  Make elements with the HTML hidden attribute stay hidden by default.
*/

  [hidden]:where(:not([hidden="until-found"])) {
    display: none !important;
  }
}

@layer utilities {
  @tailwind utilities;
}
`,"index.css":`@layer theme, base, components, utilities;

@layer theme {
  @theme default {
    --font-sans:
      ui-sans-serif, system-ui, sans-serif, "Apple Color Emoji",
      "Segoe UI Emoji", "Segoe UI Symbol", "Noto Color Emoji";
    --font-serif: ui-serif, Georgia, Cambria, "Times New Roman", Times, serif;
    --font-mono:
      ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono",
      "Courier New", monospace;

    --color-red-50: oklch(97.1% 0.013 17.38);
    --color-red-100: oklch(93.6% 0.032 17.717);
    --color-red-200: oklch(88.5% 0.062 18.334);
    --color-red-300: oklch(80.8% 0.114 19.571);
    --color-red-400: oklch(70.4% 0.191 22.216);
    --color-red-500: oklch(63.7% 0.237 25.331);
    --color-red-600: oklch(57.7% 0.245 27.325);
    --color-red-700: oklch(50.5% 0.213 27.518);
    --color-red-800: oklch(44.4% 0.177 26.899);
    --color-red-900: oklch(39.6% 0.141 25.723);
    --color-red-950: oklch(25.8% 0.092 26.042);

    --color-orange-50: oklch(98% 0.016 73.684);
    --color-orange-100: oklch(95.4% 0.038 75.164);
    --color-orange-200: oklch(90.1% 0.076 70.697);
    --color-orange-300: oklch(83.7% 0.128 66.29);
    --color-orange-400: oklch(75% 0.183 55.934);
    --color-orange-500: oklch(70.5% 0.213 47.604);
    --color-orange-600: oklch(64.6% 0.222 41.116);
    --color-orange-700: oklch(55.3% 0.195 38.402);
    --color-orange-800: oklch(47% 0.157 37.304);
    --color-orange-900: oklch(40.8% 0.123 38.172);
    --color-orange-950: oklch(26.6% 0.079 36.259);

    --color-amber-50: oklch(98.7% 0.022 95.277);
    --color-amber-100: oklch(96.2% 0.059 95.617);
    --color-amber-200: oklch(92.4% 0.12 95.746);
    --color-amber-300: oklch(87.9% 0.169 91.605);
    --color-amber-400: oklch(82.8% 0.189 84.429);
    --color-amber-500: oklch(76.9% 0.188 70.08);
    --color-amber-600: oklch(66.6% 0.179 58.318);
    --color-amber-700: oklch(55.5% 0.163 48.998);
    --color-amber-800: oklch(47.3% 0.137 46.201);
    --color-amber-900: oklch(41.4% 0.112 45.904);
    --color-amber-950: oklch(27.9% 0.077 45.635);

    --color-yellow-50: oklch(98.7% 0.026 102.212);
    --color-yellow-100: oklch(97.3% 0.071 103.193);
    --color-yellow-200: oklch(94.5% 0.129 101.54);
    --color-yellow-300: oklch(90.5% 0.182 98.111);
    --color-yellow-400: oklch(85.2% 0.199 91.936);
    --color-yellow-500: oklch(79.5% 0.184 86.047);
    --color-yellow-600: oklch(68.1% 0.162 75.834);
    --color-yellow-700: oklch(55.4% 0.135 66.442);
    --color-yellow-800: oklch(47.6% 0.114 61.907);
    --color-yellow-900: oklch(42.1% 0.095 57.708);
    --color-yellow-950: oklch(28.6% 0.066 53.813);

    --color-lime-50: oklch(98.6% 0.031 120.757);
    --color-lime-100: oklch(96.7% 0.067 122.328);
    --color-lime-200: oklch(93.8% 0.127 124.321);
    --color-lime-300: oklch(89.7% 0.196 126.665);
    --color-lime-400: oklch(84.1% 0.238 128.85);
    --color-lime-500: oklch(76.8% 0.233 130.85);
    --color-lime-600: oklch(64.8% 0.2 131.684);
    --color-lime-700: oklch(53.2% 0.157 131.589);
    --color-lime-800: oklch(45.3% 0.124 130.933);
    --color-lime-900: oklch(40.5% 0.101 131.063);
    --color-lime-950: oklch(27.4% 0.072 132.109);

    --color-green-50: oklch(98.2% 0.018 155.826);
    --color-green-100: oklch(96.2% 0.044 156.743);
    --color-green-200: oklch(92.5% 0.084 155.995);
    --color-green-300: oklch(87.1% 0.15 154.449);
    --color-green-400: oklch(79.2% 0.209 151.711);
    --color-green-500: oklch(72.3% 0.219 149.579);
    --color-green-600: oklch(62.7% 0.194 149.214);
    --color-green-700: oklch(52.7% 0.154 150.069);
    --color-green-800: oklch(44.8% 0.119 151.328);
    --color-green-900: oklch(39.3% 0.095 152.535);
    --color-green-950: oklch(26.6% 0.065 152.934);

    --color-emerald-50: oklch(97.9% 0.021 166.113);
    --color-emerald-100: oklch(95% 0.052 163.051);
    --color-emerald-200: oklch(90.5% 0.093 164.15);
    --color-emerald-300: oklch(84.5% 0.143 164.978);
    --color-emerald-400: oklch(76.5% 0.177 163.223);
    --color-emerald-500: oklch(69.6% 0.17 162.48);
    --color-emerald-600: oklch(59.6% 0.145 163.225);
    --color-emerald-700: oklch(50.8% 0.118 165.612);
    --color-emerald-800: oklch(43.2% 0.095 166.913);
    --color-emerald-900: oklch(37.8% 0.077 168.94);
    --color-emerald-950: oklch(26.2% 0.051 172.552);

    --color-teal-50: oklch(98.4% 0.014 180.72);
    --color-teal-100: oklch(95.3% 0.051 180.801);
    --color-teal-200: oklch(91% 0.096 180.426);
    --color-teal-300: oklch(85.5% 0.138 181.071);
    --color-teal-400: oklch(77.7% 0.152 181.912);
    --color-teal-500: oklch(70.4% 0.14 182.503);
    --color-teal-600: oklch(60% 0.118 184.704);
    --color-teal-700: oklch(51.1% 0.096 186.391);
    --color-teal-800: oklch(43.7% 0.078 188.216);
    --color-teal-900: oklch(38.6% 0.063 188.416);
    --color-teal-950: oklch(27.7% 0.046 192.524);

    --color-cyan-50: oklch(98.4% 0.019 200.873);
    --color-cyan-100: oklch(95.6% 0.045 203.388);
    --color-cyan-200: oklch(91.7% 0.08 205.041);
    --color-cyan-300: oklch(86.5% 0.127 207.078);
    --color-cyan-400: oklch(78.9% 0.154 211.53);
    --color-cyan-500: oklch(71.5% 0.143 215.221);
    --color-cyan-600: oklch(60.9% 0.126 221.723);
    --color-cyan-700: oklch(52% 0.105 223.128);
    --color-cyan-800: oklch(45% 0.085 224.283);
    --color-cyan-900: oklch(39.8% 0.07 227.392);
    --color-cyan-950: oklch(30.2% 0.056 229.695);

    --color-sky-50: oklch(97.7% 0.013 236.62);
    --color-sky-100: oklch(95.1% 0.026 236.824);
    --color-sky-200: oklch(90.1% 0.058 230.902);
    --color-sky-300: oklch(82.8% 0.111 230.318);
    --color-sky-400: oklch(74.6% 0.16 232.661);
    --color-sky-500: oklch(68.5% 0.169 237.323);
    --color-sky-600: oklch(58.8% 0.158 241.966);
    --color-sky-700: oklch(50% 0.134 242.749);
    --color-sky-800: oklch(44.3% 0.11 240.79);
    --color-sky-900: oklch(39.1% 0.09 240.876);
    --color-sky-950: oklch(29.3% 0.066 243.157);

    --color-blue-50: oklch(97% 0.014 254.604);
    --color-blue-100: oklch(93.2% 0.032 255.585);
    --color-blue-200: oklch(88.2% 0.059 254.128);
    --color-blue-300: oklch(80.9% 0.105 251.813);
    --color-blue-400: oklch(70.7% 0.165 254.624);
    --color-blue-500: oklch(62.3% 0.214 259.815);
    --color-blue-600: oklch(54.6% 0.245 262.881);
    --color-blue-700: oklch(48.8% 0.243 264.376);
    --color-blue-800: oklch(42.4% 0.199 265.638);
    --color-blue-900: oklch(37.9% 0.146 265.522);
    --color-blue-950: oklch(28.2% 0.091 267.935);

    --color-indigo-50: oklch(96.2% 0.018 272.314);
    --color-indigo-100: oklch(93% 0.034 272.788);
    --color-indigo-200: oklch(87% 0.065 274.039);
    --color-indigo-300: oklch(78.5% 0.115 274.713);
    --color-indigo-400: oklch(67.3% 0.182 276.935);
    --color-indigo-500: oklch(58.5% 0.233 277.117);
    --color-indigo-600: oklch(51.1% 0.262 276.966);
    --color-indigo-700: oklch(45.7% 0.24 277.023);
    --color-indigo-800: oklch(39.8% 0.195 277.366);
    --color-indigo-900: oklch(35.9% 0.144 278.697);
    --color-indigo-950: oklch(25.7% 0.09 281.288);

    --color-violet-50: oklch(96.9% 0.016 293.756);
    --color-violet-100: oklch(94.3% 0.029 294.588);
    --color-violet-200: oklch(89.4% 0.057 293.283);
    --color-violet-300: oklch(81.1% 0.111 293.571);
    --color-violet-400: oklch(70.2% 0.183 293.541);
    --color-violet-500: oklch(60.6% 0.25 292.717);
    --color-violet-600: oklch(54.1% 0.281 293.009);
    --color-violet-700: oklch(49.1% 0.27 292.581);
    --color-violet-800: oklch(43.2% 0.232 292.759);
    --color-violet-900: oklch(38% 0.189 293.745);
    --color-violet-950: oklch(28.3% 0.141 291.089);

    --color-purple-50: oklch(97.7% 0.014 308.299);
    --color-purple-100: oklch(94.6% 0.033 307.174);
    --color-purple-200: oklch(90.2% 0.063 306.703);
    --color-purple-300: oklch(82.7% 0.119 306.383);
    --color-purple-400: oklch(71.4% 0.203 305.504);
    --color-purple-500: oklch(62.7% 0.265 303.9);
    --color-purple-600: oklch(55.8% 0.288 302.321);
    --color-purple-700: oklch(49.6% 0.265 301.924);
    --color-purple-800: oklch(43.8% 0.218 303.724);
    --color-purple-900: oklch(38.1% 0.176 304.987);
    --color-purple-950: oklch(29.1% 0.149 302.717);

    --color-fuchsia-50: oklch(97.7% 0.017 320.058);
    --color-fuchsia-100: oklch(95.2% 0.037 318.852);
    --color-fuchsia-200: oklch(90.3% 0.076 319.62);
    --color-fuchsia-300: oklch(83.3% 0.145 321.434);
    --color-fuchsia-400: oklch(74% 0.238 322.16);
    --color-fuchsia-500: oklch(66.7% 0.295 322.15);
    --color-fuchsia-600: oklch(59.1% 0.293 322.896);
    --color-fuchsia-700: oklch(51.8% 0.253 323.949);
    --color-fuchsia-800: oklch(45.2% 0.211 324.591);
    --color-fuchsia-900: oklch(40.1% 0.17 325.612);
    --color-fuchsia-950: oklch(29.3% 0.136 325.661);

    --color-pink-50: oklch(97.1% 0.014 343.198);
    --color-pink-100: oklch(94.8% 0.028 342.258);
    --color-pink-200: oklch(89.9% 0.061 343.231);
    --color-pink-300: oklch(82.3% 0.12 346.018);
    --color-pink-400: oklch(71.8% 0.202 349.761);
    --color-pink-500: oklch(65.6% 0.241 354.308);
    --color-pink-600: oklch(59.2% 0.249 0.584);
    --color-pink-700: oklch(52.5% 0.223 3.958);
    --color-pink-800: oklch(45.9% 0.187 3.815);
    --color-pink-900: oklch(40.8% 0.153 2.432);
    --color-pink-950: oklch(28.4% 0.109 3.907);

    --color-rose-50: oklch(96.9% 0.015 12.422);
    --color-rose-100: oklch(94.1% 0.03 12.58);
    --color-rose-200: oklch(89.2% 0.058 10.001);
    --color-rose-300: oklch(81% 0.117 11.638);
    --color-rose-400: oklch(71.2% 0.194 13.428);
    --color-rose-500: oklch(64.5% 0.246 16.439);
    --color-rose-600: oklch(58.6% 0.253 17.585);
    --color-rose-700: oklch(51.4% 0.222 16.935);
    --color-rose-800: oklch(45.5% 0.188 13.697);
    --color-rose-900: oklch(41% 0.159 10.272);
    --color-rose-950: oklch(27.1% 0.105 12.094);

    --color-slate-50: oklch(98.4% 0.003 247.858);
    --color-slate-100: oklch(96.8% 0.007 247.896);
    --color-slate-200: oklch(92.9% 0.013 255.508);
    --color-slate-300: oklch(86.9% 0.022 252.894);
    --color-slate-400: oklch(70.4% 0.04 256.788);
    --color-slate-500: oklch(55.4% 0.046 257.417);
    --color-slate-600: oklch(44.6% 0.043 257.281);
    --color-slate-700: oklch(37.2% 0.044 257.287);
    --color-slate-800: oklch(27.9% 0.041 260.031);
    --color-slate-900: oklch(20.8% 0.042 265.755);
    --color-slate-950: oklch(12.9% 0.042 264.695);

    --color-gray-50: oklch(98.5% 0.002 247.839);
    --color-gray-100: oklch(96.7% 0.003 264.542);
    --color-gray-200: oklch(92.8% 0.006 264.531);
    --color-gray-300: oklch(87.2% 0.01 258.338);
    --color-gray-400: oklch(70.7% 0.022 261.325);
    --color-gray-500: oklch(55.1% 0.027 264.364);
    --color-gray-600: oklch(44.6% 0.03 256.802);
    --color-gray-700: oklch(37.3% 0.034 259.733);
    --color-gray-800: oklch(27.8% 0.033 256.848);
    --color-gray-900: oklch(21% 0.034 264.665);
    --color-gray-950: oklch(13% 0.028 261.692);

    --color-zinc-50: oklch(98.5% 0 0);
    --color-zinc-100: oklch(96.7% 0.001 286.375);
    --color-zinc-200: oklch(92% 0.004 286.32);
    --color-zinc-300: oklch(87.1% 0.006 286.286);
    --color-zinc-400: oklch(70.5% 0.015 286.067);
    --color-zinc-500: oklch(55.2% 0.016 285.938);
    --color-zinc-600: oklch(44.2% 0.017 285.786);
    --color-zinc-700: oklch(37% 0.013 285.805);
    --color-zinc-800: oklch(27.4% 0.006 286.033);
    --color-zinc-900: oklch(21% 0.006 285.885);
    --color-zinc-950: oklch(14.1% 0.005 285.823);

    --color-neutral-50: oklch(98.5% 0 0);
    --color-neutral-100: oklch(97% 0 0);
    --color-neutral-200: oklch(92.2% 0 0);
    --color-neutral-300: oklch(87% 0 0);
    --color-neutral-400: oklch(70.8% 0 0);
    --color-neutral-500: oklch(55.6% 0 0);
    --color-neutral-600: oklch(43.9% 0 0);
    --color-neutral-700: oklch(37.1% 0 0);
    --color-neutral-800: oklch(26.9% 0 0);
    --color-neutral-900: oklch(20.5% 0 0);
    --color-neutral-950: oklch(14.5% 0 0);

    --color-stone-50: oklch(98.5% 0.001 106.423);
    --color-stone-100: oklch(97% 0.001 106.424);
    --color-stone-200: oklch(92.3% 0.003 48.717);
    --color-stone-300: oklch(86.9% 0.005 56.366);
    --color-stone-400: oklch(70.9% 0.01 56.259);
    --color-stone-500: oklch(55.3% 0.013 58.071);
    --color-stone-600: oklch(44.4% 0.011 73.639);
    --color-stone-700: oklch(37.4% 0.01 67.558);
    --color-stone-800: oklch(26.8% 0.007 34.298);
    --color-stone-900: oklch(21.6% 0.006 56.043);
    --color-stone-950: oklch(14.7% 0.004 49.25);

    --color-black: #000;
    --color-white: #fff;

    --spacing: 0.25rem;

    --breakpoint-sm: 40rem;
    --breakpoint-md: 48rem;
    --breakpoint-lg: 64rem;
    --breakpoint-xl: 80rem;
    --breakpoint-2xl: 96rem;

    --container-3xs: 16rem;
    --container-2xs: 18rem;
    --container-xs: 20rem;
    --container-sm: 24rem;
    --container-md: 28rem;
    --container-lg: 32rem;
    --container-xl: 36rem;
    --container-2xl: 42rem;
    --container-3xl: 48rem;
    --container-4xl: 56rem;
    --container-5xl: 64rem;
    --container-6xl: 72rem;
    --container-7xl: 80rem;

    --text-xs: 0.75rem;
    --text-xs--line-height: calc(1 / 0.75);
    --text-sm: 0.875rem;
    --text-sm--line-height: calc(1.25 / 0.875);
    --text-base: 1rem;
    --text-base--line-height: calc(1.5 / 1);
    --text-lg: 1.125rem;
    --text-lg--line-height: calc(1.75 / 1.125);
    --text-xl: 1.25rem;
    --text-xl--line-height: calc(1.75 / 1.25);
    --text-2xl: 1.5rem;
    --text-2xl--line-height: calc(2 / 1.5);
    --text-3xl: 1.875rem;
    --text-3xl--line-height: calc(2.25 / 1.875);
    --text-4xl: 2.25rem;
    --text-4xl--line-height: calc(2.5 / 2.25);
    --text-5xl: 3rem;
    --text-5xl--line-height: 1;
    --text-6xl: 3.75rem;
    --text-6xl--line-height: 1;
    --text-7xl: 4.5rem;
    --text-7xl--line-height: 1;
    --text-8xl: 6rem;
    --text-8xl--line-height: 1;
    --text-9xl: 8rem;
    --text-9xl--line-height: 1;

    --font-weight-thin: 100;
    --font-weight-extralight: 200;
    --font-weight-light: 300;
    --font-weight-normal: 400;
    --font-weight-medium: 500;
    --font-weight-semibold: 600;
    --font-weight-bold: 700;
    --font-weight-extrabold: 800;
    --font-weight-black: 900;

    --tracking-tighter: -0.05em;
    --tracking-tight: -0.025em;
    --tracking-normal: 0em;
    --tracking-wide: 0.025em;
    --tracking-wider: 0.05em;
    --tracking-widest: 0.1em;

    --leading-tight: 1.25;
    --leading-snug: 1.375;
    --leading-normal: 1.5;
    --leading-relaxed: 1.625;
    --leading-loose: 2;

    --radius-xs: 0.125rem;
    --radius-sm: 0.25rem;
    --radius-md: 0.375rem;
    --radius-lg: 0.5rem;
    --radius-xl: 0.75rem;
    --radius-2xl: 1rem;
    --radius-3xl: 1.5rem;
    --radius-4xl: 2rem;

    --shadow-2xs: 0 1px rgb(0 0 0 / 0.05);
    --shadow-xs: 0 1px 2px 0 rgb(0 0 0 / 0.05);
    --shadow-sm: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
    --shadow-md:
      0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1);
    --shadow-lg:
      0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1);
    --shadow-xl:
      0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1);
    --shadow-2xl: 0 25px 50px -12px rgb(0 0 0 / 0.25);

    --inset-shadow-2xs: inset 0 1px rgb(0 0 0 / 0.05);
    --inset-shadow-xs: inset 0 1px 1px rgb(0 0 0 / 0.05);
    --inset-shadow-sm: inset 0 2px 4px rgb(0 0 0 / 0.05);

    --drop-shadow-xs: 0 1px 1px rgb(0 0 0 / 0.05);
    --drop-shadow-sm: 0 1px 2px rgb(0 0 0 / 0.15);
    --drop-shadow-md: 0 3px 3px rgb(0 0 0 / 0.12);
    --drop-shadow-lg: 0 4px 4px rgb(0 0 0 / 0.15);
    --drop-shadow-xl: 0 9px 7px rgb(0 0 0 / 0.1);
    --drop-shadow-2xl: 0 25px 25px rgb(0 0 0 / 0.15);

    --text-shadow-2xs: 0px 1px 0px rgb(0 0 0 / 0.15);
    --text-shadow-xs: 0px 1px 1px rgb(0 0 0 / 0.2);
    --text-shadow-sm:
      0px 1px 0px rgb(0 0 0 / 0.075), 0px 1px 1px rgb(0 0 0 / 0.075),
      0px 2px 2px rgb(0 0 0 / 0.075);
    --text-shadow-md:
      0px 1px 1px rgb(0 0 0 / 0.1), 0px 1px 2px rgb(0 0 0 / 0.1),
      0px 2px 4px rgb(0 0 0 / 0.1);
    --text-shadow-lg:
      0px 1px 2px rgb(0 0 0 / 0.1), 0px 3px 2px rgb(0 0 0 / 0.1),
      0px 4px 8px rgb(0 0 0 / 0.1);

    --ease-in: cubic-bezier(0.4, 0, 1, 1);
    --ease-out: cubic-bezier(0, 0, 0.2, 1);
    --ease-in-out: cubic-bezier(0.4, 0, 0.2, 1);

    --animate-spin: spin 1s linear infinite;
    --animate-ping: ping 1s cubic-bezier(0, 0, 0.2, 1) infinite;
    --animate-pulse: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite;
    --animate-bounce: bounce 1s infinite;

    @keyframes spin {
      to {
        transform: rotate(360deg);
      }
    }

    @keyframes ping {
      75%,
      100% {
        transform: scale(2);
        opacity: 0;
      }
    }

    @keyframes pulse {
      50% {
        opacity: 0.5;
      }
    }

    @keyframes bounce {
      0%,
      100% {
        transform: translateY(-25%);
        animation-timing-function: cubic-bezier(0.8, 0, 1, 1);
      }

      50% {
        transform: none;
        animation-timing-function: cubic-bezier(0, 0, 0.2, 1);
      }
    }

    --blur-xs: 4px;
    --blur-sm: 8px;
    --blur-md: 12px;
    --blur-lg: 16px;
    --blur-xl: 24px;
    --blur-2xl: 40px;
    --blur-3xl: 64px;

    --perspective-dramatic: 100px;
    --perspective-near: 300px;
    --perspective-normal: 500px;
    --perspective-midrange: 800px;
    --perspective-distant: 1200px;

    --aspect-video: 16 / 9;

    --default-transition-duration: 150ms;
    --default-transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1);
    --default-font-family: --theme(--font-sans, initial);
    --default-font-feature-settings: --theme(
      --font-sans--font-feature-settings,
      initial
    );
    --default-font-variation-settings: --theme(
      --font-sans--font-variation-settings,
      initial
    );
    --default-mono-font-family: --theme(--font-mono, initial);
    --default-mono-font-feature-settings: --theme(
      --font-mono--font-feature-settings,
      initial
    );
    --default-mono-font-variation-settings: --theme(
      --font-mono--font-variation-settings,
      initial
    );
  }

  /* Deprecated */
  @theme default inline reference {
    --blur: 8px;
    --shadow: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
    --shadow-inner: inset 0 2px 4px 0 rgb(0 0 0 / 0.05);
    --drop-shadow: 0 1px 2px rgb(0 0 0 / 0.1), 0 1px 1px rgb(0 0 0 / 0.06);
    --radius: 0.25rem;
    --max-width-prose: 65ch;
  }
}

@layer base {
  /*
  1. Prevent padding and border from affecting element width. (https://github.com/mozdevs/cssremedy/issues/4)
  2. Remove default margins and padding
  3. Reset all borders.
*/

  *,
  ::after,
  ::before,
  ::backdrop,
  ::file-selector-button {
    box-sizing: border-box; /* 1 */
    margin: 0; /* 2 */
    padding: 0; /* 2 */
    border: 0 solid; /* 3 */
  }

  /*
  1. Use a consistent sensible line-height in all browsers.
  2. Prevent adjustments of font size after orientation changes in iOS.
  3. Use a more readable tab size.
  4. Use the user's configured \`sans\` font-family by default.
  5. Use the user's configured \`sans\` font-feature-settings by default.
  6. Use the user's configured \`sans\` font-variation-settings by default.
  7. Disable tap highlights on iOS.
*/

  html,
  :host {
    line-height: 1.5; /* 1 */
    -webkit-text-size-adjust: 100%; /* 2 */
    tab-size: 4; /* 3 */
    font-family: --theme(
      --default-font-family,
      ui-sans-serif,
      system-ui,
      sans-serif,
      "Apple Color Emoji",
      "Segoe UI Emoji",
      "Segoe UI Symbol",
      "Noto Color Emoji"
    ); /* 4 */
    font-feature-settings: --theme(
      --default-font-feature-settings,
      normal
    ); /* 5 */
    font-variation-settings: --theme(
      --default-font-variation-settings,
      normal
    ); /* 6 */
    -webkit-tap-highlight-color: transparent; /* 7 */
  }

  /*
  1. Add the correct height in Firefox.
  2. Correct the inheritance of border color in Firefox. (https://bugzilla.mozilla.org/show_bug.cgi?id=190655)
  3. Reset the default border style to a 1px solid border.
*/

  hr {
    height: 0; /* 1 */
    color: inherit; /* 2 */
    border-top-width: 1px; /* 3 */
  }

  /*
  Add the correct text decoration in Chrome, Edge, and Safari.
*/

  abbr:where([title]) {
    -webkit-text-decoration: underline dotted;
    text-decoration: underline dotted;
  }

  /*
  Remove the default font size and weight for headings.
*/

  h1,
  h2,
  h3,
  h4,
  h5,
  h6 {
    font-size: inherit;
    font-weight: inherit;
  }

  /*
  Reset links to optimize for opt-in styling instead of opt-out.
*/

  a {
    color: inherit;
    -webkit-text-decoration: inherit;
    text-decoration: inherit;
  }

  /*
  Add the correct font weight in Edge and Safari.
*/

  b,
  strong {
    font-weight: bolder;
  }

  /*
  1. Use the user's configured \`mono\` font-family by default.
  2. Use the user's configured \`mono\` font-feature-settings by default.
  3. Use the user's configured \`mono\` font-variation-settings by default.
  4. Correct the odd \`em\` font sizing in all browsers.
*/

  code,
  kbd,
  samp,
  pre {
    font-family: --theme(
      --default-mono-font-family,
      ui-monospace,
      SFMono-Regular,
      Menlo,
      Monaco,
      Consolas,
      "Liberation Mono",
      "Courier New",
      monospace
    ); /* 1 */
    font-feature-settings: --theme(
      --default-mono-font-feature-settings,
      normal
    ); /* 2 */
    font-variation-settings: --theme(
      --default-mono-font-variation-settings,
      normal
    ); /* 3 */
    font-size: 1em; /* 4 */
  }

  /*
  Add the correct font size in all browsers.
*/

  small {
    font-size: 80%;
  }

  /*
  Prevent \`sub\` and \`sup\` elements from affecting the line height in all browsers.
*/

  sub,
  sup {
    font-size: 75%;
    line-height: 0;
    position: relative;
    vertical-align: baseline;
  }

  sub {
    bottom: -0.25em;
  }

  sup {
    top: -0.5em;
  }

  /*
  1. Remove text indentation from table contents in Chrome and Safari. (https://bugs.chromium.org/p/chromium/issues/detail?id=999088, https://bugs.webkit.org/show_bug.cgi?id=201297)
  2. Correct table border color inheritance in all Chrome and Safari. (https://bugs.chromium.org/p/chromium/issues/detail?id=935729, https://bugs.webkit.org/show_bug.cgi?id=195016)
  3. Remove gaps between table borders by default.
*/

  table {
    text-indent: 0; /* 1 */
    border-color: inherit; /* 2 */
    border-collapse: collapse; /* 3 */
  }

  /*
  Use the modern Firefox focus style for all focusable elements.
*/

  :-moz-focusring {
    outline: auto;
  }

  /*
  Add the correct vertical alignment in Chrome and Firefox.
*/

  progress {
    vertical-align: baseline;
  }

  /*
  Add the correct display in Chrome and Safari.
*/

  summary {
    display: list-item;
  }

  /*
  Make lists unstyled by default.
*/

  ol,
  ul,
  menu {
    list-style: none;
  }

  /*
  1. Make replaced elements \`display: block\` by default. (https://github.com/mozdevs/cssremedy/issues/14)
  2. Add \`vertical-align: middle\` to align replaced elements more sensibly by default. (https://github.com/jensimmons/cssremedy/issues/14#issuecomment-634934210)
      This can trigger a poorly considered lint error in some tools but is included by design.
*/

  img,
  svg,
  video,
  canvas,
  audio,
  iframe,
  embed,
  object {
    display: block; /* 1 */
    vertical-align: middle; /* 2 */
  }

  /*
  Constrain images and videos to the parent width and preserve their intrinsic aspect ratio. (https://github.com/mozdevs/cssremedy/issues/14)
*/

  img,
  video {
    max-width: 100%;
    height: auto;
  }

  /*
  1. Inherit font styles in all browsers.
  2. Remove border radius in all browsers.
  3. Remove background color in all browsers.
  4. Ensure consistent opacity for disabled states in all browsers.
*/

  button,
  input,
  select,
  optgroup,
  textarea,
  ::file-selector-button {
    font: inherit; /* 1 */
    font-feature-settings: inherit; /* 1 */
    font-variation-settings: inherit; /* 1 */
    letter-spacing: inherit; /* 1 */
    color: inherit; /* 1 */
    border-radius: 0; /* 2 */
    background-color: transparent; /* 3 */
    opacity: 1; /* 4 */
  }

  /*
  Restore default font weight.
*/

  :where(select:is([multiple], [size])) optgroup {
    font-weight: bolder;
  }

  /*
  Restore indentation.
*/

  :where(select:is([multiple], [size])) optgroup option {
    padding-inline-start: 20px;
  }

  /*
  Restore space after button.
*/

  ::file-selector-button {
    margin-inline-end: 4px;
  }

  /*
  Reset the default placeholder opacity in Firefox. (https://github.com/tailwindlabs/tailwindcss/issues/3300)
*/

  ::placeholder {
    opacity: 1;
  }

  /*
  Set the default placeholder color to a semi-transparent version of the current text color in browsers that do not
  crash when using \`color-mix(\u2026)\` with \`currentcolor\`. (https://github.com/tailwindlabs/tailwindcss/issues/17194)
*/

  @supports (not (-webkit-appearance: -apple-pay-button)) /* Not Safari */ or
    (contain-intrinsic-size: 1px) /* Safari 17+ */ {
    ::placeholder {
      color: color-mix(in oklab, currentcolor 50%, transparent);
    }
  }

  /*
  Prevent resizing textareas horizontally by default.
*/

  textarea {
    resize: vertical;
  }

  /*
  Remove the inner padding in Chrome and Safari on macOS.
*/

  ::-webkit-search-decoration {
    -webkit-appearance: none;
  }

  /*
  1. Ensure date/time inputs have the same height when empty in iOS Safari.
  2. Ensure text alignment can be changed on date/time inputs in iOS Safari.
*/

  ::-webkit-date-and-time-value {
    min-height: 1lh; /* 1 */
    text-align: inherit; /* 2 */
  }

  /*
  Prevent height from changing on date/time inputs in macOS Safari when the input is set to \`display: block\`.
*/

  ::-webkit-datetime-edit {
    display: inline-flex;
  }

  /*
  Remove excess padding from pseudo-elements in date/time inputs to ensure consistent height across browsers.
*/

  ::-webkit-datetime-edit-fields-wrapper {
    padding: 0;
  }

  ::-webkit-datetime-edit,
  ::-webkit-datetime-edit-year-field,
  ::-webkit-datetime-edit-month-field,
  ::-webkit-datetime-edit-day-field,
  ::-webkit-datetime-edit-hour-field,
  ::-webkit-datetime-edit-minute-field,
  ::-webkit-datetime-edit-second-field,
  ::-webkit-datetime-edit-millisecond-field,
  ::-webkit-datetime-edit-meridiem-field {
    padding-block: 0;
  }

  /*
  Center dropdown marker shown on inputs with paired \`<datalist>\`s in Chrome. (https://github.com/tailwindlabs/tailwindcss/issues/18499)
*/

  ::-webkit-calendar-picker-indicator {
    line-height: 1;
  }

  /*
  Remove the additional \`:invalid\` styles in Firefox. (https://github.com/mozilla/gecko-dev/blob/2f9eacd9d3d995c937b4251a5557d95d494c9be1/layout/style/res/forms.css#L728-L737)
*/

  :-moz-ui-invalid {
    box-shadow: none;
  }

  /*
  Correct the inability to style the border radius in iOS Safari.
*/

  button,
  input:where([type="button"], [type="reset"], [type="submit"]),
  ::file-selector-button {
    appearance: button;
  }

  /*
  Correct the cursor style of increment and decrement buttons in Safari.
*/

  ::-webkit-inner-spin-button,
  ::-webkit-outer-spin-button {
    height: auto;
  }

  /*
  Make elements with the HTML hidden attribute stay hidden by default.
*/

  [hidden]:where(:not([hidden="until-found"])) {
    display: none !important;
  }
}

@layer utilities {
  @tailwind utilities;
}
`,"tailwindcss/theme.css":`@theme default {
  --font-sans:
    ui-sans-serif, system-ui, sans-serif, 'Apple Color Emoji', 'Segoe UI Emoji', 'Segoe UI Symbol',
    'Noto Color Emoji';
  --font-serif: ui-serif, Georgia, Cambria, 'Times New Roman', Times, serif;
  --font-mono:
    ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, 'Liberation Mono', 'Courier New',
    monospace;

  --color-red-50: oklch(97.1% 0.013 17.38);
  --color-red-100: oklch(93.6% 0.032 17.717);
  --color-red-200: oklch(88.5% 0.062 18.334);
  --color-red-300: oklch(80.8% 0.114 19.571);
  --color-red-400: oklch(70.4% 0.191 22.216);
  --color-red-500: oklch(63.7% 0.237 25.331);
  --color-red-600: oklch(57.7% 0.245 27.325);
  --color-red-700: oklch(50.5% 0.213 27.518);
  --color-red-800: oklch(44.4% 0.177 26.899);
  --color-red-900: oklch(39.6% 0.141 25.723);
  --color-red-950: oklch(25.8% 0.092 26.042);

  --color-orange-50: oklch(98% 0.016 73.684);
  --color-orange-100: oklch(95.4% 0.038 75.164);
  --color-orange-200: oklch(90.1% 0.076 70.697);
  --color-orange-300: oklch(83.7% 0.128 66.29);
  --color-orange-400: oklch(75% 0.183 55.934);
  --color-orange-500: oklch(70.5% 0.213 47.604);
  --color-orange-600: oklch(64.6% 0.222 41.116);
  --color-orange-700: oklch(55.3% 0.195 38.402);
  --color-orange-800: oklch(47% 0.157 37.304);
  --color-orange-900: oklch(40.8% 0.123 38.172);
  --color-orange-950: oklch(26.6% 0.079 36.259);

  --color-amber-50: oklch(98.7% 0.022 95.277);
  --color-amber-100: oklch(96.2% 0.059 95.617);
  --color-amber-200: oklch(92.4% 0.12 95.746);
  --color-amber-300: oklch(87.9% 0.169 91.605);
  --color-amber-400: oklch(82.8% 0.189 84.429);
  --color-amber-500: oklch(76.9% 0.188 70.08);
  --color-amber-600: oklch(66.6% 0.179 58.318);
  --color-amber-700: oklch(55.5% 0.163 48.998);
  --color-amber-800: oklch(47.3% 0.137 46.201);
  --color-amber-900: oklch(41.4% 0.112 45.904);
  --color-amber-950: oklch(27.9% 0.077 45.635);

  --color-yellow-50: oklch(98.7% 0.026 102.212);
  --color-yellow-100: oklch(97.3% 0.071 103.193);
  --color-yellow-200: oklch(94.5% 0.129 101.54);
  --color-yellow-300: oklch(90.5% 0.182 98.111);
  --color-yellow-400: oklch(85.2% 0.199 91.936);
  --color-yellow-500: oklch(79.5% 0.184 86.047);
  --color-yellow-600: oklch(68.1% 0.162 75.834);
  --color-yellow-700: oklch(55.4% 0.135 66.442);
  --color-yellow-800: oklch(47.6% 0.114 61.907);
  --color-yellow-900: oklch(42.1% 0.095 57.708);
  --color-yellow-950: oklch(28.6% 0.066 53.813);

  --color-lime-50: oklch(98.6% 0.031 120.757);
  --color-lime-100: oklch(96.7% 0.067 122.328);
  --color-lime-200: oklch(93.8% 0.127 124.321);
  --color-lime-300: oklch(89.7% 0.196 126.665);
  --color-lime-400: oklch(84.1% 0.238 128.85);
  --color-lime-500: oklch(76.8% 0.233 130.85);
  --color-lime-600: oklch(64.8% 0.2 131.684);
  --color-lime-700: oklch(53.2% 0.157 131.589);
  --color-lime-800: oklch(45.3% 0.124 130.933);
  --color-lime-900: oklch(40.5% 0.101 131.063);
  --color-lime-950: oklch(27.4% 0.072 132.109);

  --color-green-50: oklch(98.2% 0.018 155.826);
  --color-green-100: oklch(96.2% 0.044 156.743);
  --color-green-200: oklch(92.5% 0.084 155.995);
  --color-green-300: oklch(87.1% 0.15 154.449);
  --color-green-400: oklch(79.2% 0.209 151.711);
  --color-green-500: oklch(72.3% 0.219 149.579);
  --color-green-600: oklch(62.7% 0.194 149.214);
  --color-green-700: oklch(52.7% 0.154 150.069);
  --color-green-800: oklch(44.8% 0.119 151.328);
  --color-green-900: oklch(39.3% 0.095 152.535);
  --color-green-950: oklch(26.6% 0.065 152.934);

  --color-emerald-50: oklch(97.9% 0.021 166.113);
  --color-emerald-100: oklch(95% 0.052 163.051);
  --color-emerald-200: oklch(90.5% 0.093 164.15);
  --color-emerald-300: oklch(84.5% 0.143 164.978);
  --color-emerald-400: oklch(76.5% 0.177 163.223);
  --color-emerald-500: oklch(69.6% 0.17 162.48);
  --color-emerald-600: oklch(59.6% 0.145 163.225);
  --color-emerald-700: oklch(50.8% 0.118 165.612);
  --color-emerald-800: oklch(43.2% 0.095 166.913);
  --color-emerald-900: oklch(37.8% 0.077 168.94);
  --color-emerald-950: oklch(26.2% 0.051 172.552);

  --color-teal-50: oklch(98.4% 0.014 180.72);
  --color-teal-100: oklch(95.3% 0.051 180.801);
  --color-teal-200: oklch(91% 0.096 180.426);
  --color-teal-300: oklch(85.5% 0.138 181.071);
  --color-teal-400: oklch(77.7% 0.152 181.912);
  --color-teal-500: oklch(70.4% 0.14 182.503);
  --color-teal-600: oklch(60% 0.118 184.704);
  --color-teal-700: oklch(51.1% 0.096 186.391);
  --color-teal-800: oklch(43.7% 0.078 188.216);
  --color-teal-900: oklch(38.6% 0.063 188.416);
  --color-teal-950: oklch(27.7% 0.046 192.524);

  --color-cyan-50: oklch(98.4% 0.019 200.873);
  --color-cyan-100: oklch(95.6% 0.045 203.388);
  --color-cyan-200: oklch(91.7% 0.08 205.041);
  --color-cyan-300: oklch(86.5% 0.127 207.078);
  --color-cyan-400: oklch(78.9% 0.154 211.53);
  --color-cyan-500: oklch(71.5% 0.143 215.221);
  --color-cyan-600: oklch(60.9% 0.126 221.723);
  --color-cyan-700: oklch(52% 0.105 223.128);
  --color-cyan-800: oklch(45% 0.085 224.283);
  --color-cyan-900: oklch(39.8% 0.07 227.392);
  --color-cyan-950: oklch(30.2% 0.056 229.695);

  --color-sky-50: oklch(97.7% 0.013 236.62);
  --color-sky-100: oklch(95.1% 0.026 236.824);
  --color-sky-200: oklch(90.1% 0.058 230.902);
  --color-sky-300: oklch(82.8% 0.111 230.318);
  --color-sky-400: oklch(74.6% 0.16 232.661);
  --color-sky-500: oklch(68.5% 0.169 237.323);
  --color-sky-600: oklch(58.8% 0.158 241.966);
  --color-sky-700: oklch(50% 0.134 242.749);
  --color-sky-800: oklch(44.3% 0.11 240.79);
  --color-sky-900: oklch(39.1% 0.09 240.876);
  --color-sky-950: oklch(29.3% 0.066 243.157);

  --color-blue-50: oklch(97% 0.014 254.604);
  --color-blue-100: oklch(93.2% 0.032 255.585);
  --color-blue-200: oklch(88.2% 0.059 254.128);
  --color-blue-300: oklch(80.9% 0.105 251.813);
  --color-blue-400: oklch(70.7% 0.165 254.624);
  --color-blue-500: oklch(62.3% 0.214 259.815);
  --color-blue-600: oklch(54.6% 0.245 262.881);
  --color-blue-700: oklch(48.8% 0.243 264.376);
  --color-blue-800: oklch(42.4% 0.199 265.638);
  --color-blue-900: oklch(37.9% 0.146 265.522);
  --color-blue-950: oklch(28.2% 0.091 267.935);

  --color-indigo-50: oklch(96.2% 0.018 272.314);
  --color-indigo-100: oklch(93% 0.034 272.788);
  --color-indigo-200: oklch(87% 0.065 274.039);
  --color-indigo-300: oklch(78.5% 0.115 274.713);
  --color-indigo-400: oklch(67.3% 0.182 276.935);
  --color-indigo-500: oklch(58.5% 0.233 277.117);
  --color-indigo-600: oklch(51.1% 0.262 276.966);
  --color-indigo-700: oklch(45.7% 0.24 277.023);
  --color-indigo-800: oklch(39.8% 0.195 277.366);
  --color-indigo-900: oklch(35.9% 0.144 278.697);
  --color-indigo-950: oklch(25.7% 0.09 281.288);

  --color-violet-50: oklch(96.9% 0.016 293.756);
  --color-violet-100: oklch(94.3% 0.029 294.588);
  --color-violet-200: oklch(89.4% 0.057 293.283);
  --color-violet-300: oklch(81.1% 0.111 293.571);
  --color-violet-400: oklch(70.2% 0.183 293.541);
  --color-violet-500: oklch(60.6% 0.25 292.717);
  --color-violet-600: oklch(54.1% 0.281 293.009);
  --color-violet-700: oklch(49.1% 0.27 292.581);
  --color-violet-800: oklch(43.2% 0.232 292.759);
  --color-violet-900: oklch(38% 0.189 293.745);
  --color-violet-950: oklch(28.3% 0.141 291.089);

  --color-purple-50: oklch(97.7% 0.014 308.299);
  --color-purple-100: oklch(94.6% 0.033 307.174);
  --color-purple-200: oklch(90.2% 0.063 306.703);
  --color-purple-300: oklch(82.7% 0.119 306.383);
  --color-purple-400: oklch(71.4% 0.203 305.504);
  --color-purple-500: oklch(62.7% 0.265 303.9);
  --color-purple-600: oklch(55.8% 0.288 302.321);
  --color-purple-700: oklch(49.6% 0.265 301.924);
  --color-purple-800: oklch(43.8% 0.218 303.724);
  --color-purple-900: oklch(38.1% 0.176 304.987);
  --color-purple-950: oklch(29.1% 0.149 302.717);

  --color-fuchsia-50: oklch(97.7% 0.017 320.058);
  --color-fuchsia-100: oklch(95.2% 0.037 318.852);
  --color-fuchsia-200: oklch(90.3% 0.076 319.62);
  --color-fuchsia-300: oklch(83.3% 0.145 321.434);
  --color-fuchsia-400: oklch(74% 0.238 322.16);
  --color-fuchsia-500: oklch(66.7% 0.295 322.15);
  --color-fuchsia-600: oklch(59.1% 0.293 322.896);
  --color-fuchsia-700: oklch(51.8% 0.253 323.949);
  --color-fuchsia-800: oklch(45.2% 0.211 324.591);
  --color-fuchsia-900: oklch(40.1% 0.17 325.612);
  --color-fuchsia-950: oklch(29.3% 0.136 325.661);

  --color-pink-50: oklch(97.1% 0.014 343.198);
  --color-pink-100: oklch(94.8% 0.028 342.258);
  --color-pink-200: oklch(89.9% 0.061 343.231);
  --color-pink-300: oklch(82.3% 0.12 346.018);
  --color-pink-400: oklch(71.8% 0.202 349.761);
  --color-pink-500: oklch(65.6% 0.241 354.308);
  --color-pink-600: oklch(59.2% 0.249 0.584);
  --color-pink-700: oklch(52.5% 0.223 3.958);
  --color-pink-800: oklch(45.9% 0.187 3.815);
  --color-pink-900: oklch(40.8% 0.153 2.432);
  --color-pink-950: oklch(28.4% 0.109 3.907);

  --color-rose-50: oklch(96.9% 0.015 12.422);
  --color-rose-100: oklch(94.1% 0.03 12.58);
  --color-rose-200: oklch(89.2% 0.058 10.001);
  --color-rose-300: oklch(81% 0.117 11.638);
  --color-rose-400: oklch(71.2% 0.194 13.428);
  --color-rose-500: oklch(64.5% 0.246 16.439);
  --color-rose-600: oklch(58.6% 0.253 17.585);
  --color-rose-700: oklch(51.4% 0.222 16.935);
  --color-rose-800: oklch(45.5% 0.188 13.697);
  --color-rose-900: oklch(41% 0.159 10.272);
  --color-rose-950: oklch(27.1% 0.105 12.094);

  --color-slate-50: oklch(98.4% 0.003 247.858);
  --color-slate-100: oklch(96.8% 0.007 247.896);
  --color-slate-200: oklch(92.9% 0.013 255.508);
  --color-slate-300: oklch(86.9% 0.022 252.894);
  --color-slate-400: oklch(70.4% 0.04 256.788);
  --color-slate-500: oklch(55.4% 0.046 257.417);
  --color-slate-600: oklch(44.6% 0.043 257.281);
  --color-slate-700: oklch(37.2% 0.044 257.287);
  --color-slate-800: oklch(27.9% 0.041 260.031);
  --color-slate-900: oklch(20.8% 0.042 265.755);
  --color-slate-950: oklch(12.9% 0.042 264.695);

  --color-gray-50: oklch(98.5% 0.002 247.839);
  --color-gray-100: oklch(96.7% 0.003 264.542);
  --color-gray-200: oklch(92.8% 0.006 264.531);
  --color-gray-300: oklch(87.2% 0.01 258.338);
  --color-gray-400: oklch(70.7% 0.022 261.325);
  --color-gray-500: oklch(55.1% 0.027 264.364);
  --color-gray-600: oklch(44.6% 0.03 256.802);
  --color-gray-700: oklch(37.3% 0.034 259.733);
  --color-gray-800: oklch(27.8% 0.033 256.848);
  --color-gray-900: oklch(21% 0.034 264.665);
  --color-gray-950: oklch(13% 0.028 261.692);

  --color-zinc-50: oklch(98.5% 0 0);
  --color-zinc-100: oklch(96.7% 0.001 286.375);
  --color-zinc-200: oklch(92% 0.004 286.32);
  --color-zinc-300: oklch(87.1% 0.006 286.286);
  --color-zinc-400: oklch(70.5% 0.015 286.067);
  --color-zinc-500: oklch(55.2% 0.016 285.938);
  --color-zinc-600: oklch(44.2% 0.017 285.786);
  --color-zinc-700: oklch(37% 0.013 285.805);
  --color-zinc-800: oklch(27.4% 0.006 286.033);
  --color-zinc-900: oklch(21% 0.006 285.885);
  --color-zinc-950: oklch(14.1% 0.005 285.823);

  --color-neutral-50: oklch(98.5% 0 0);
  --color-neutral-100: oklch(97% 0 0);
  --color-neutral-200: oklch(92.2% 0 0);
  --color-neutral-300: oklch(87% 0 0);
  --color-neutral-400: oklch(70.8% 0 0);
  --color-neutral-500: oklch(55.6% 0 0);
  --color-neutral-600: oklch(43.9% 0 0);
  --color-neutral-700: oklch(37.1% 0 0);
  --color-neutral-800: oklch(26.9% 0 0);
  --color-neutral-900: oklch(20.5% 0 0);
  --color-neutral-950: oklch(14.5% 0 0);

  --color-stone-50: oklch(98.5% 0.001 106.423);
  --color-stone-100: oklch(97% 0.001 106.424);
  --color-stone-200: oklch(92.3% 0.003 48.717);
  --color-stone-300: oklch(86.9% 0.005 56.366);
  --color-stone-400: oklch(70.9% 0.01 56.259);
  --color-stone-500: oklch(55.3% 0.013 58.071);
  --color-stone-600: oklch(44.4% 0.011 73.639);
  --color-stone-700: oklch(37.4% 0.01 67.558);
  --color-stone-800: oklch(26.8% 0.007 34.298);
  --color-stone-900: oklch(21.6% 0.006 56.043);
  --color-stone-950: oklch(14.7% 0.004 49.25);

  --color-black: #000;
  --color-white: #fff;

  --spacing: 0.25rem;

  --breakpoint-sm: 40rem;
  --breakpoint-md: 48rem;
  --breakpoint-lg: 64rem;
  --breakpoint-xl: 80rem;
  --breakpoint-2xl: 96rem;

  --container-3xs: 16rem;
  --container-2xs: 18rem;
  --container-xs: 20rem;
  --container-sm: 24rem;
  --container-md: 28rem;
  --container-lg: 32rem;
  --container-xl: 36rem;
  --container-2xl: 42rem;
  --container-3xl: 48rem;
  --container-4xl: 56rem;
  --container-5xl: 64rem;
  --container-6xl: 72rem;
  --container-7xl: 80rem;

  --text-xs: 0.75rem;
  --text-xs--line-height: calc(1 / 0.75);
  --text-sm: 0.875rem;
  --text-sm--line-height: calc(1.25 / 0.875);
  --text-base: 1rem;
  --text-base--line-height: calc(1.5 / 1);
  --text-lg: 1.125rem;
  --text-lg--line-height: calc(1.75 / 1.125);
  --text-xl: 1.25rem;
  --text-xl--line-height: calc(1.75 / 1.25);
  --text-2xl: 1.5rem;
  --text-2xl--line-height: calc(2 / 1.5);
  --text-3xl: 1.875rem;
  --text-3xl--line-height: calc(2.25 / 1.875);
  --text-4xl: 2.25rem;
  --text-4xl--line-height: calc(2.5 / 2.25);
  --text-5xl: 3rem;
  --text-5xl--line-height: 1;
  --text-6xl: 3.75rem;
  --text-6xl--line-height: 1;
  --text-7xl: 4.5rem;
  --text-7xl--line-height: 1;
  --text-8xl: 6rem;
  --text-8xl--line-height: 1;
  --text-9xl: 8rem;
  --text-9xl--line-height: 1;

  --font-weight-thin: 100;
  --font-weight-extralight: 200;
  --font-weight-light: 300;
  --font-weight-normal: 400;
  --font-weight-medium: 500;
  --font-weight-semibold: 600;
  --font-weight-bold: 700;
  --font-weight-extrabold: 800;
  --font-weight-black: 900;

  --tracking-tighter: -0.05em;
  --tracking-tight: -0.025em;
  --tracking-normal: 0em;
  --tracking-wide: 0.025em;
  --tracking-wider: 0.05em;
  --tracking-widest: 0.1em;

  --leading-tight: 1.25;
  --leading-snug: 1.375;
  --leading-normal: 1.5;
  --leading-relaxed: 1.625;
  --leading-loose: 2;

  --radius-xs: 0.125rem;
  --radius-sm: 0.25rem;
  --radius-md: 0.375rem;
  --radius-lg: 0.5rem;
  --radius-xl: 0.75rem;
  --radius-2xl: 1rem;
  --radius-3xl: 1.5rem;
  --radius-4xl: 2rem;

  --shadow-2xs: 0 1px rgb(0 0 0 / 0.05);
  --shadow-xs: 0 1px 2px 0 rgb(0 0 0 / 0.05);
  --shadow-sm: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
  --shadow-md: 0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1);
  --shadow-lg: 0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1);
  --shadow-xl: 0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1);
  --shadow-2xl: 0 25px 50px -12px rgb(0 0 0 / 0.25);

  --inset-shadow-2xs: inset 0 1px rgb(0 0 0 / 0.05);
  --inset-shadow-xs: inset 0 1px 1px rgb(0 0 0 / 0.05);
  --inset-shadow-sm: inset 0 2px 4px rgb(0 0 0 / 0.05);

  --drop-shadow-xs: 0 1px 1px rgb(0 0 0 / 0.05);
  --drop-shadow-sm: 0 1px 2px rgb(0 0 0 / 0.15);
  --drop-shadow-md: 0 3px 3px rgb(0 0 0 / 0.12);
  --drop-shadow-lg: 0 4px 4px rgb(0 0 0 / 0.15);
  --drop-shadow-xl: 0 9px 7px rgb(0 0 0 / 0.1);
  --drop-shadow-2xl: 0 25px 25px rgb(0 0 0 / 0.15);

  --text-shadow-2xs: 0px 1px 0px rgb(0 0 0 / 0.15);
  --text-shadow-xs: 0px 1px 1px rgb(0 0 0 / 0.2);
  --text-shadow-sm:
    0px 1px 0px rgb(0 0 0 / 0.075), 0px 1px 1px rgb(0 0 0 / 0.075), 0px 2px 2px rgb(0 0 0 / 0.075);
  --text-shadow-md:
    0px 1px 1px rgb(0 0 0 / 0.1), 0px 1px 2px rgb(0 0 0 / 0.1), 0px 2px 4px rgb(0 0 0 / 0.1);
  --text-shadow-lg:
    0px 1px 2px rgb(0 0 0 / 0.1), 0px 3px 2px rgb(0 0 0 / 0.1), 0px 4px 8px rgb(0 0 0 / 0.1);

  --ease-in: cubic-bezier(0.4, 0, 1, 1);
  --ease-out: cubic-bezier(0, 0, 0.2, 1);
  --ease-in-out: cubic-bezier(0.4, 0, 0.2, 1);

  --animate-spin: spin 1s linear infinite;
  --animate-ping: ping 1s cubic-bezier(0, 0, 0.2, 1) infinite;
  --animate-pulse: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite;
  --animate-bounce: bounce 1s infinite;

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @keyframes ping {
    75%,
    100% {
      transform: scale(2);
      opacity: 0;
    }
  }

  @keyframes pulse {
    50% {
      opacity: 0.5;
    }
  }

  @keyframes bounce {
    0%,
    100% {
      transform: translateY(-25%);
      animation-timing-function: cubic-bezier(0.8, 0, 1, 1);
    }

    50% {
      transform: none;
      animation-timing-function: cubic-bezier(0, 0, 0.2, 1);
    }
  }

  --blur-xs: 4px;
  --blur-sm: 8px;
  --blur-md: 12px;
  --blur-lg: 16px;
  --blur-xl: 24px;
  --blur-2xl: 40px;
  --blur-3xl: 64px;

  --perspective-dramatic: 100px;
  --perspective-near: 300px;
  --perspective-normal: 500px;
  --perspective-midrange: 800px;
  --perspective-distant: 1200px;

  --aspect-video: 16 / 9;

  --default-transition-duration: 150ms;
  --default-transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1);
  --default-font-family: --theme(--font-sans, initial);
  --default-font-feature-settings: --theme(--font-sans--font-feature-settings, initial);
  --default-font-variation-settings: --theme(--font-sans--font-variation-settings, initial);
  --default-mono-font-family: --theme(--font-mono, initial);
  --default-mono-font-feature-settings: --theme(--font-mono--font-feature-settings, initial);
  --default-mono-font-variation-settings: --theme(--font-mono--font-variation-settings, initial);
}

/* Deprecated */
@theme default inline reference {
  --blur: 8px;
  --shadow: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
  --shadow-inner: inset 0 2px 4px 0 rgb(0 0 0 / 0.05);
  --drop-shadow: 0 1px 2px rgb(0 0 0 / 0.1), 0 1px 1px rgb(0 0 0 / 0.06);
  --radius: 0.25rem;
  --max-width-prose: 65ch;
}
`,"theme.css":`@theme default {
  --font-sans:
    ui-sans-serif, system-ui, sans-serif, 'Apple Color Emoji', 'Segoe UI Emoji', 'Segoe UI Symbol',
    'Noto Color Emoji';
  --font-serif: ui-serif, Georgia, Cambria, 'Times New Roman', Times, serif;
  --font-mono:
    ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, 'Liberation Mono', 'Courier New',
    monospace;

  --color-red-50: oklch(97.1% 0.013 17.38);
  --color-red-100: oklch(93.6% 0.032 17.717);
  --color-red-200: oklch(88.5% 0.062 18.334);
  --color-red-300: oklch(80.8% 0.114 19.571);
  --color-red-400: oklch(70.4% 0.191 22.216);
  --color-red-500: oklch(63.7% 0.237 25.331);
  --color-red-600: oklch(57.7% 0.245 27.325);
  --color-red-700: oklch(50.5% 0.213 27.518);
  --color-red-800: oklch(44.4% 0.177 26.899);
  --color-red-900: oklch(39.6% 0.141 25.723);
  --color-red-950: oklch(25.8% 0.092 26.042);

  --color-orange-50: oklch(98% 0.016 73.684);
  --color-orange-100: oklch(95.4% 0.038 75.164);
  --color-orange-200: oklch(90.1% 0.076 70.697);
  --color-orange-300: oklch(83.7% 0.128 66.29);
  --color-orange-400: oklch(75% 0.183 55.934);
  --color-orange-500: oklch(70.5% 0.213 47.604);
  --color-orange-600: oklch(64.6% 0.222 41.116);
  --color-orange-700: oklch(55.3% 0.195 38.402);
  --color-orange-800: oklch(47% 0.157 37.304);
  --color-orange-900: oklch(40.8% 0.123 38.172);
  --color-orange-950: oklch(26.6% 0.079 36.259);

  --color-amber-50: oklch(98.7% 0.022 95.277);
  --color-amber-100: oklch(96.2% 0.059 95.617);
  --color-amber-200: oklch(92.4% 0.12 95.746);
  --color-amber-300: oklch(87.9% 0.169 91.605);
  --color-amber-400: oklch(82.8% 0.189 84.429);
  --color-amber-500: oklch(76.9% 0.188 70.08);
  --color-amber-600: oklch(66.6% 0.179 58.318);
  --color-amber-700: oklch(55.5% 0.163 48.998);
  --color-amber-800: oklch(47.3% 0.137 46.201);
  --color-amber-900: oklch(41.4% 0.112 45.904);
  --color-amber-950: oklch(27.9% 0.077 45.635);

  --color-yellow-50: oklch(98.7% 0.026 102.212);
  --color-yellow-100: oklch(97.3% 0.071 103.193);
  --color-yellow-200: oklch(94.5% 0.129 101.54);
  --color-yellow-300: oklch(90.5% 0.182 98.111);
  --color-yellow-400: oklch(85.2% 0.199 91.936);
  --color-yellow-500: oklch(79.5% 0.184 86.047);
  --color-yellow-600: oklch(68.1% 0.162 75.834);
  --color-yellow-700: oklch(55.4% 0.135 66.442);
  --color-yellow-800: oklch(47.6% 0.114 61.907);
  --color-yellow-900: oklch(42.1% 0.095 57.708);
  --color-yellow-950: oklch(28.6% 0.066 53.813);

  --color-lime-50: oklch(98.6% 0.031 120.757);
  --color-lime-100: oklch(96.7% 0.067 122.328);
  --color-lime-200: oklch(93.8% 0.127 124.321);
  --color-lime-300: oklch(89.7% 0.196 126.665);
  --color-lime-400: oklch(84.1% 0.238 128.85);
  --color-lime-500: oklch(76.8% 0.233 130.85);
  --color-lime-600: oklch(64.8% 0.2 131.684);
  --color-lime-700: oklch(53.2% 0.157 131.589);
  --color-lime-800: oklch(45.3% 0.124 130.933);
  --color-lime-900: oklch(40.5% 0.101 131.063);
  --color-lime-950: oklch(27.4% 0.072 132.109);

  --color-green-50: oklch(98.2% 0.018 155.826);
  --color-green-100: oklch(96.2% 0.044 156.743);
  --color-green-200: oklch(92.5% 0.084 155.995);
  --color-green-300: oklch(87.1% 0.15 154.449);
  --color-green-400: oklch(79.2% 0.209 151.711);
  --color-green-500: oklch(72.3% 0.219 149.579);
  --color-green-600: oklch(62.7% 0.194 149.214);
  --color-green-700: oklch(52.7% 0.154 150.069);
  --color-green-800: oklch(44.8% 0.119 151.328);
  --color-green-900: oklch(39.3% 0.095 152.535);
  --color-green-950: oklch(26.6% 0.065 152.934);

  --color-emerald-50: oklch(97.9% 0.021 166.113);
  --color-emerald-100: oklch(95% 0.052 163.051);
  --color-emerald-200: oklch(90.5% 0.093 164.15);
  --color-emerald-300: oklch(84.5% 0.143 164.978);
  --color-emerald-400: oklch(76.5% 0.177 163.223);
  --color-emerald-500: oklch(69.6% 0.17 162.48);
  --color-emerald-600: oklch(59.6% 0.145 163.225);
  --color-emerald-700: oklch(50.8% 0.118 165.612);
  --color-emerald-800: oklch(43.2% 0.095 166.913);
  --color-emerald-900: oklch(37.8% 0.077 168.94);
  --color-emerald-950: oklch(26.2% 0.051 172.552);

  --color-teal-50: oklch(98.4% 0.014 180.72);
  --color-teal-100: oklch(95.3% 0.051 180.801);
  --color-teal-200: oklch(91% 0.096 180.426);
  --color-teal-300: oklch(85.5% 0.138 181.071);
  --color-teal-400: oklch(77.7% 0.152 181.912);
  --color-teal-500: oklch(70.4% 0.14 182.503);
  --color-teal-600: oklch(60% 0.118 184.704);
  --color-teal-700: oklch(51.1% 0.096 186.391);
  --color-teal-800: oklch(43.7% 0.078 188.216);
  --color-teal-900: oklch(38.6% 0.063 188.416);
  --color-teal-950: oklch(27.7% 0.046 192.524);

  --color-cyan-50: oklch(98.4% 0.019 200.873);
  --color-cyan-100: oklch(95.6% 0.045 203.388);
  --color-cyan-200: oklch(91.7% 0.08 205.041);
  --color-cyan-300: oklch(86.5% 0.127 207.078);
  --color-cyan-400: oklch(78.9% 0.154 211.53);
  --color-cyan-500: oklch(71.5% 0.143 215.221);
  --color-cyan-600: oklch(60.9% 0.126 221.723);
  --color-cyan-700: oklch(52% 0.105 223.128);
  --color-cyan-800: oklch(45% 0.085 224.283);
  --color-cyan-900: oklch(39.8% 0.07 227.392);
  --color-cyan-950: oklch(30.2% 0.056 229.695);

  --color-sky-50: oklch(97.7% 0.013 236.62);
  --color-sky-100: oklch(95.1% 0.026 236.824);
  --color-sky-200: oklch(90.1% 0.058 230.902);
  --color-sky-300: oklch(82.8% 0.111 230.318);
  --color-sky-400: oklch(74.6% 0.16 232.661);
  --color-sky-500: oklch(68.5% 0.169 237.323);
  --color-sky-600: oklch(58.8% 0.158 241.966);
  --color-sky-700: oklch(50% 0.134 242.749);
  --color-sky-800: oklch(44.3% 0.11 240.79);
  --color-sky-900: oklch(39.1% 0.09 240.876);
  --color-sky-950: oklch(29.3% 0.066 243.157);

  --color-blue-50: oklch(97% 0.014 254.604);
  --color-blue-100: oklch(93.2% 0.032 255.585);
  --color-blue-200: oklch(88.2% 0.059 254.128);
  --color-blue-300: oklch(80.9% 0.105 251.813);
  --color-blue-400: oklch(70.7% 0.165 254.624);
  --color-blue-500: oklch(62.3% 0.214 259.815);
  --color-blue-600: oklch(54.6% 0.245 262.881);
  --color-blue-700: oklch(48.8% 0.243 264.376);
  --color-blue-800: oklch(42.4% 0.199 265.638);
  --color-blue-900: oklch(37.9% 0.146 265.522);
  --color-blue-950: oklch(28.2% 0.091 267.935);

  --color-indigo-50: oklch(96.2% 0.018 272.314);
  --color-indigo-100: oklch(93% 0.034 272.788);
  --color-indigo-200: oklch(87% 0.065 274.039);
  --color-indigo-300: oklch(78.5% 0.115 274.713);
  --color-indigo-400: oklch(67.3% 0.182 276.935);
  --color-indigo-500: oklch(58.5% 0.233 277.117);
  --color-indigo-600: oklch(51.1% 0.262 276.966);
  --color-indigo-700: oklch(45.7% 0.24 277.023);
  --color-indigo-800: oklch(39.8% 0.195 277.366);
  --color-indigo-900: oklch(35.9% 0.144 278.697);
  --color-indigo-950: oklch(25.7% 0.09 281.288);

  --color-violet-50: oklch(96.9% 0.016 293.756);
  --color-violet-100: oklch(94.3% 0.029 294.588);
  --color-violet-200: oklch(89.4% 0.057 293.283);
  --color-violet-300: oklch(81.1% 0.111 293.571);
  --color-violet-400: oklch(70.2% 0.183 293.541);
  --color-violet-500: oklch(60.6% 0.25 292.717);
  --color-violet-600: oklch(54.1% 0.281 293.009);
  --color-violet-700: oklch(49.1% 0.27 292.581);
  --color-violet-800: oklch(43.2% 0.232 292.759);
  --color-violet-900: oklch(38% 0.189 293.745);
  --color-violet-950: oklch(28.3% 0.141 291.089);

  --color-purple-50: oklch(97.7% 0.014 308.299);
  --color-purple-100: oklch(94.6% 0.033 307.174);
  --color-purple-200: oklch(90.2% 0.063 306.703);
  --color-purple-300: oklch(82.7% 0.119 306.383);
  --color-purple-400: oklch(71.4% 0.203 305.504);
  --color-purple-500: oklch(62.7% 0.265 303.9);
  --color-purple-600: oklch(55.8% 0.288 302.321);
  --color-purple-700: oklch(49.6% 0.265 301.924);
  --color-purple-800: oklch(43.8% 0.218 303.724);
  --color-purple-900: oklch(38.1% 0.176 304.987);
  --color-purple-950: oklch(29.1% 0.149 302.717);

  --color-fuchsia-50: oklch(97.7% 0.017 320.058);
  --color-fuchsia-100: oklch(95.2% 0.037 318.852);
  --color-fuchsia-200: oklch(90.3% 0.076 319.62);
  --color-fuchsia-300: oklch(83.3% 0.145 321.434);
  --color-fuchsia-400: oklch(74% 0.238 322.16);
  --color-fuchsia-500: oklch(66.7% 0.295 322.15);
  --color-fuchsia-600: oklch(59.1% 0.293 322.896);
  --color-fuchsia-700: oklch(51.8% 0.253 323.949);
  --color-fuchsia-800: oklch(45.2% 0.211 324.591);
  --color-fuchsia-900: oklch(40.1% 0.17 325.612);
  --color-fuchsia-950: oklch(29.3% 0.136 325.661);

  --color-pink-50: oklch(97.1% 0.014 343.198);
  --color-pink-100: oklch(94.8% 0.028 342.258);
  --color-pink-200: oklch(89.9% 0.061 343.231);
  --color-pink-300: oklch(82.3% 0.12 346.018);
  --color-pink-400: oklch(71.8% 0.202 349.761);
  --color-pink-500: oklch(65.6% 0.241 354.308);
  --color-pink-600: oklch(59.2% 0.249 0.584);
  --color-pink-700: oklch(52.5% 0.223 3.958);
  --color-pink-800: oklch(45.9% 0.187 3.815);
  --color-pink-900: oklch(40.8% 0.153 2.432);
  --color-pink-950: oklch(28.4% 0.109 3.907);

  --color-rose-50: oklch(96.9% 0.015 12.422);
  --color-rose-100: oklch(94.1% 0.03 12.58);
  --color-rose-200: oklch(89.2% 0.058 10.001);
  --color-rose-300: oklch(81% 0.117 11.638);
  --color-rose-400: oklch(71.2% 0.194 13.428);
  --color-rose-500: oklch(64.5% 0.246 16.439);
  --color-rose-600: oklch(58.6% 0.253 17.585);
  --color-rose-700: oklch(51.4% 0.222 16.935);
  --color-rose-800: oklch(45.5% 0.188 13.697);
  --color-rose-900: oklch(41% 0.159 10.272);
  --color-rose-950: oklch(27.1% 0.105 12.094);

  --color-slate-50: oklch(98.4% 0.003 247.858);
  --color-slate-100: oklch(96.8% 0.007 247.896);
  --color-slate-200: oklch(92.9% 0.013 255.508);
  --color-slate-300: oklch(86.9% 0.022 252.894);
  --color-slate-400: oklch(70.4% 0.04 256.788);
  --color-slate-500: oklch(55.4% 0.046 257.417);
  --color-slate-600: oklch(44.6% 0.043 257.281);
  --color-slate-700: oklch(37.2% 0.044 257.287);
  --color-slate-800: oklch(27.9% 0.041 260.031);
  --color-slate-900: oklch(20.8% 0.042 265.755);
  --color-slate-950: oklch(12.9% 0.042 264.695);

  --color-gray-50: oklch(98.5% 0.002 247.839);
  --color-gray-100: oklch(96.7% 0.003 264.542);
  --color-gray-200: oklch(92.8% 0.006 264.531);
  --color-gray-300: oklch(87.2% 0.01 258.338);
  --color-gray-400: oklch(70.7% 0.022 261.325);
  --color-gray-500: oklch(55.1% 0.027 264.364);
  --color-gray-600: oklch(44.6% 0.03 256.802);
  --color-gray-700: oklch(37.3% 0.034 259.733);
  --color-gray-800: oklch(27.8% 0.033 256.848);
  --color-gray-900: oklch(21% 0.034 264.665);
  --color-gray-950: oklch(13% 0.028 261.692);

  --color-zinc-50: oklch(98.5% 0 0);
  --color-zinc-100: oklch(96.7% 0.001 286.375);
  --color-zinc-200: oklch(92% 0.004 286.32);
  --color-zinc-300: oklch(87.1% 0.006 286.286);
  --color-zinc-400: oklch(70.5% 0.015 286.067);
  --color-zinc-500: oklch(55.2% 0.016 285.938);
  --color-zinc-600: oklch(44.2% 0.017 285.786);
  --color-zinc-700: oklch(37% 0.013 285.805);
  --color-zinc-800: oklch(27.4% 0.006 286.033);
  --color-zinc-900: oklch(21% 0.006 285.885);
  --color-zinc-950: oklch(14.1% 0.005 285.823);

  --color-neutral-50: oklch(98.5% 0 0);
  --color-neutral-100: oklch(97% 0 0);
  --color-neutral-200: oklch(92.2% 0 0);
  --color-neutral-300: oklch(87% 0 0);
  --color-neutral-400: oklch(70.8% 0 0);
  --color-neutral-500: oklch(55.6% 0 0);
  --color-neutral-600: oklch(43.9% 0 0);
  --color-neutral-700: oklch(37.1% 0 0);
  --color-neutral-800: oklch(26.9% 0 0);
  --color-neutral-900: oklch(20.5% 0 0);
  --color-neutral-950: oklch(14.5% 0 0);

  --color-stone-50: oklch(98.5% 0.001 106.423);
  --color-stone-100: oklch(97% 0.001 106.424);
  --color-stone-200: oklch(92.3% 0.003 48.717);
  --color-stone-300: oklch(86.9% 0.005 56.366);
  --color-stone-400: oklch(70.9% 0.01 56.259);
  --color-stone-500: oklch(55.3% 0.013 58.071);
  --color-stone-600: oklch(44.4% 0.011 73.639);
  --color-stone-700: oklch(37.4% 0.01 67.558);
  --color-stone-800: oklch(26.8% 0.007 34.298);
  --color-stone-900: oklch(21.6% 0.006 56.043);
  --color-stone-950: oklch(14.7% 0.004 49.25);

  --color-black: #000;
  --color-white: #fff;

  --spacing: 0.25rem;

  --breakpoint-sm: 40rem;
  --breakpoint-md: 48rem;
  --breakpoint-lg: 64rem;
  --breakpoint-xl: 80rem;
  --breakpoint-2xl: 96rem;

  --container-3xs: 16rem;
  --container-2xs: 18rem;
  --container-xs: 20rem;
  --container-sm: 24rem;
  --container-md: 28rem;
  --container-lg: 32rem;
  --container-xl: 36rem;
  --container-2xl: 42rem;
  --container-3xl: 48rem;
  --container-4xl: 56rem;
  --container-5xl: 64rem;
  --container-6xl: 72rem;
  --container-7xl: 80rem;

  --text-xs: 0.75rem;
  --text-xs--line-height: calc(1 / 0.75);
  --text-sm: 0.875rem;
  --text-sm--line-height: calc(1.25 / 0.875);
  --text-base: 1rem;
  --text-base--line-height: calc(1.5 / 1);
  --text-lg: 1.125rem;
  --text-lg--line-height: calc(1.75 / 1.125);
  --text-xl: 1.25rem;
  --text-xl--line-height: calc(1.75 / 1.25);
  --text-2xl: 1.5rem;
  --text-2xl--line-height: calc(2 / 1.5);
  --text-3xl: 1.875rem;
  --text-3xl--line-height: calc(2.25 / 1.875);
  --text-4xl: 2.25rem;
  --text-4xl--line-height: calc(2.5 / 2.25);
  --text-5xl: 3rem;
  --text-5xl--line-height: 1;
  --text-6xl: 3.75rem;
  --text-6xl--line-height: 1;
  --text-7xl: 4.5rem;
  --text-7xl--line-height: 1;
  --text-8xl: 6rem;
  --text-8xl--line-height: 1;
  --text-9xl: 8rem;
  --text-9xl--line-height: 1;

  --font-weight-thin: 100;
  --font-weight-extralight: 200;
  --font-weight-light: 300;
  --font-weight-normal: 400;
  --font-weight-medium: 500;
  --font-weight-semibold: 600;
  --font-weight-bold: 700;
  --font-weight-extrabold: 800;
  --font-weight-black: 900;

  --tracking-tighter: -0.05em;
  --tracking-tight: -0.025em;
  --tracking-normal: 0em;
  --tracking-wide: 0.025em;
  --tracking-wider: 0.05em;
  --tracking-widest: 0.1em;

  --leading-tight: 1.25;
  --leading-snug: 1.375;
  --leading-normal: 1.5;
  --leading-relaxed: 1.625;
  --leading-loose: 2;

  --radius-xs: 0.125rem;
  --radius-sm: 0.25rem;
  --radius-md: 0.375rem;
  --radius-lg: 0.5rem;
  --radius-xl: 0.75rem;
  --radius-2xl: 1rem;
  --radius-3xl: 1.5rem;
  --radius-4xl: 2rem;

  --shadow-2xs: 0 1px rgb(0 0 0 / 0.05);
  --shadow-xs: 0 1px 2px 0 rgb(0 0 0 / 0.05);
  --shadow-sm: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
  --shadow-md: 0 4px 6px -1px rgb(0 0 0 / 0.1), 0 2px 4px -2px rgb(0 0 0 / 0.1);
  --shadow-lg: 0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1);
  --shadow-xl: 0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1);
  --shadow-2xl: 0 25px 50px -12px rgb(0 0 0 / 0.25);

  --inset-shadow-2xs: inset 0 1px rgb(0 0 0 / 0.05);
  --inset-shadow-xs: inset 0 1px 1px rgb(0 0 0 / 0.05);
  --inset-shadow-sm: inset 0 2px 4px rgb(0 0 0 / 0.05);

  --drop-shadow-xs: 0 1px 1px rgb(0 0 0 / 0.05);
  --drop-shadow-sm: 0 1px 2px rgb(0 0 0 / 0.15);
  --drop-shadow-md: 0 3px 3px rgb(0 0 0 / 0.12);
  --drop-shadow-lg: 0 4px 4px rgb(0 0 0 / 0.15);
  --drop-shadow-xl: 0 9px 7px rgb(0 0 0 / 0.1);
  --drop-shadow-2xl: 0 25px 25px rgb(0 0 0 / 0.15);

  --text-shadow-2xs: 0px 1px 0px rgb(0 0 0 / 0.15);
  --text-shadow-xs: 0px 1px 1px rgb(0 0 0 / 0.2);
  --text-shadow-sm:
    0px 1px 0px rgb(0 0 0 / 0.075), 0px 1px 1px rgb(0 0 0 / 0.075), 0px 2px 2px rgb(0 0 0 / 0.075);
  --text-shadow-md:
    0px 1px 1px rgb(0 0 0 / 0.1), 0px 1px 2px rgb(0 0 0 / 0.1), 0px 2px 4px rgb(0 0 0 / 0.1);
  --text-shadow-lg:
    0px 1px 2px rgb(0 0 0 / 0.1), 0px 3px 2px rgb(0 0 0 / 0.1), 0px 4px 8px rgb(0 0 0 / 0.1);

  --ease-in: cubic-bezier(0.4, 0, 1, 1);
  --ease-out: cubic-bezier(0, 0, 0.2, 1);
  --ease-in-out: cubic-bezier(0.4, 0, 0.2, 1);

  --animate-spin: spin 1s linear infinite;
  --animate-ping: ping 1s cubic-bezier(0, 0, 0.2, 1) infinite;
  --animate-pulse: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite;
  --animate-bounce: bounce 1s infinite;

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @keyframes ping {
    75%,
    100% {
      transform: scale(2);
      opacity: 0;
    }
  }

  @keyframes pulse {
    50% {
      opacity: 0.5;
    }
  }

  @keyframes bounce {
    0%,
    100% {
      transform: translateY(-25%);
      animation-timing-function: cubic-bezier(0.8, 0, 1, 1);
    }

    50% {
      transform: none;
      animation-timing-function: cubic-bezier(0, 0, 0.2, 1);
    }
  }

  --blur-xs: 4px;
  --blur-sm: 8px;
  --blur-md: 12px;
  --blur-lg: 16px;
  --blur-xl: 24px;
  --blur-2xl: 40px;
  --blur-3xl: 64px;

  --perspective-dramatic: 100px;
  --perspective-near: 300px;
  --perspective-normal: 500px;
  --perspective-midrange: 800px;
  --perspective-distant: 1200px;

  --aspect-video: 16 / 9;

  --default-transition-duration: 150ms;
  --default-transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1);
  --default-font-family: --theme(--font-sans, initial);
  --default-font-feature-settings: --theme(--font-sans--font-feature-settings, initial);
  --default-font-variation-settings: --theme(--font-sans--font-variation-settings, initial);
  --default-mono-font-family: --theme(--font-mono, initial);
  --default-mono-font-feature-settings: --theme(--font-mono--font-feature-settings, initial);
  --default-mono-font-variation-settings: --theme(--font-mono--font-variation-settings, initial);
}

/* Deprecated */
@theme default inline reference {
  --blur: 8px;
  --shadow: 0 1px 3px 0 rgb(0 0 0 / 0.1), 0 1px 2px -1px rgb(0 0 0 / 0.1);
  --shadow-inner: inset 0 2px 4px 0 rgb(0 0 0 / 0.05);
  --drop-shadow: 0 1px 2px rgb(0 0 0 / 0.1), 0 1px 1px rgb(0 0 0 / 0.06);
  --radius: 0.25rem;
  --max-width-prose: 65ch;
}
`,"tailwindcss/preflight.css":`/*
  1. Prevent padding and border from affecting element width. (https://github.com/mozdevs/cssremedy/issues/4)
  2. Remove default margins and padding
  3. Reset all borders.
*/

*,
::after,
::before,
::backdrop,
::file-selector-button {
  box-sizing: border-box; /* 1 */
  margin: 0; /* 2 */
  padding: 0; /* 2 */
  border: 0 solid; /* 3 */
}

/*
  1. Use a consistent sensible line-height in all browsers.
  2. Prevent adjustments of font size after orientation changes in iOS.
  3. Use a more readable tab size.
  4. Use the user's configured \`sans\` font-family by default.
  5. Use the user's configured \`sans\` font-feature-settings by default.
  6. Use the user's configured \`sans\` font-variation-settings by default.
  7. Disable tap highlights on iOS.
*/

html,
:host {
  line-height: 1.5; /* 1 */
  -webkit-text-size-adjust: 100%; /* 2 */
  tab-size: 4; /* 3 */
  font-family: --theme(
    --default-font-family,
    ui-sans-serif,
    system-ui,
    sans-serif,
    'Apple Color Emoji',
    'Segoe UI Emoji',
    'Segoe UI Symbol',
    'Noto Color Emoji'
  ); /* 4 */
  font-feature-settings: --theme(--default-font-feature-settings, normal); /* 5 */
  font-variation-settings: --theme(--default-font-variation-settings, normal); /* 6 */
  -webkit-tap-highlight-color: transparent; /* 7 */
}

/*
  1. Add the correct height in Firefox.
  2. Correct the inheritance of border color in Firefox. (https://bugzilla.mozilla.org/show_bug.cgi?id=190655)
  3. Reset the default border style to a 1px solid border.
*/

hr {
  height: 0; /* 1 */
  color: inherit; /* 2 */
  border-top-width: 1px; /* 3 */
}

/*
  Add the correct text decoration in Chrome, Edge, and Safari.
*/

abbr:where([title]) {
  -webkit-text-decoration: underline dotted;
  text-decoration: underline dotted;
}

/*
  Remove the default font size and weight for headings.
*/

h1,
h2,
h3,
h4,
h5,
h6 {
  font-size: inherit;
  font-weight: inherit;
}

/*
  Reset links to optimize for opt-in styling instead of opt-out.
*/

a {
  color: inherit;
  -webkit-text-decoration: inherit;
  text-decoration: inherit;
}

/*
  Add the correct font weight in Edge and Safari.
*/

b,
strong {
  font-weight: bolder;
}

/*
  1. Use the user's configured \`mono\` font-family by default.
  2. Use the user's configured \`mono\` font-feature-settings by default.
  3. Use the user's configured \`mono\` font-variation-settings by default.
  4. Correct the odd \`em\` font sizing in all browsers.
*/

code,
kbd,
samp,
pre {
  font-family: --theme(
    --default-mono-font-family,
    ui-monospace,
    SFMono-Regular,
    Menlo,
    Monaco,
    Consolas,
    'Liberation Mono',
    'Courier New',
    monospace
  ); /* 1 */
  font-feature-settings: --theme(--default-mono-font-feature-settings, normal); /* 2 */
  font-variation-settings: --theme(--default-mono-font-variation-settings, normal); /* 3 */
  font-size: 1em; /* 4 */
}

/*
  Add the correct font size in all browsers.
*/

small {
  font-size: 80%;
}

/*
  Prevent \`sub\` and \`sup\` elements from affecting the line height in all browsers.
*/

sub,
sup {
  font-size: 75%;
  line-height: 0;
  position: relative;
  vertical-align: baseline;
}

sub {
  bottom: -0.25em;
}

sup {
  top: -0.5em;
}

/*
  1. Remove text indentation from table contents in Chrome and Safari. (https://bugs.chromium.org/p/chromium/issues/detail?id=999088, https://bugs.webkit.org/show_bug.cgi?id=201297)
  2. Correct table border color inheritance in all Chrome and Safari. (https://bugs.chromium.org/p/chromium/issues/detail?id=935729, https://bugs.webkit.org/show_bug.cgi?id=195016)
  3. Remove gaps between table borders by default.
*/

table {
  text-indent: 0; /* 1 */
  border-color: inherit; /* 2 */
  border-collapse: collapse; /* 3 */
}

/*
  Use the modern Firefox focus style for all focusable elements.
*/

:-moz-focusring {
  outline: auto;
}

/*
  Add the correct vertical alignment in Chrome and Firefox.
*/

progress {
  vertical-align: baseline;
}

/*
  Add the correct display in Chrome and Safari.
*/

summary {
  display: list-item;
}

/*
  Make lists unstyled by default.
*/

ol,
ul,
menu {
  list-style: none;
}

/*
  1. Make replaced elements \`display: block\` by default. (https://github.com/mozdevs/cssremedy/issues/14)
  2. Add \`vertical-align: middle\` to align replaced elements more sensibly by default. (https://github.com/jensimmons/cssremedy/issues/14#issuecomment-634934210)
      This can trigger a poorly considered lint error in some tools but is included by design.
*/

img,
svg,
video,
canvas,
audio,
iframe,
embed,
object {
  display: block; /* 1 */
  vertical-align: middle; /* 2 */
}

/*
  Constrain images and videos to the parent width and preserve their intrinsic aspect ratio. (https://github.com/mozdevs/cssremedy/issues/14)
*/

img,
video {
  max-width: 100%;
  height: auto;
}

/*
  1. Inherit font styles in all browsers.
  2. Remove border radius in all browsers.
  3. Remove background color in all browsers.
  4. Ensure consistent opacity for disabled states in all browsers.
*/

button,
input,
select,
optgroup,
textarea,
::file-selector-button {
  font: inherit; /* 1 */
  font-feature-settings: inherit; /* 1 */
  font-variation-settings: inherit; /* 1 */
  letter-spacing: inherit; /* 1 */
  color: inherit; /* 1 */
  border-radius: 0; /* 2 */
  background-color: transparent; /* 3 */
  opacity: 1; /* 4 */
}

/*
  Restore default font weight.
*/

:where(select:is([multiple], [size])) optgroup {
  font-weight: bolder;
}

/*
  Restore indentation.
*/

:where(select:is([multiple], [size])) optgroup option {
  padding-inline-start: 20px;
}

/*
  Restore space after button.
*/

::file-selector-button {
  margin-inline-end: 4px;
}

/*
  Reset the default placeholder opacity in Firefox. (https://github.com/tailwindlabs/tailwindcss/issues/3300)
*/

::placeholder {
  opacity: 1;
}

/*
  Set the default placeholder color to a semi-transparent version of the current text color in browsers that do not
  crash when using \`color-mix(\u2026)\` with \`currentcolor\`. (https://github.com/tailwindlabs/tailwindcss/issues/17194)
*/

@supports (not (-webkit-appearance: -apple-pay-button)) /* Not Safari */ or
  (contain-intrinsic-size: 1px) /* Safari 17+ */ {
  ::placeholder {
    color: color-mix(in oklab, currentcolor 50%, transparent);
  }
}

/*
  Prevent resizing textareas horizontally by default.
*/

textarea {
  resize: vertical;
}

/*
  Remove the inner padding in Chrome and Safari on macOS.
*/

::-webkit-search-decoration {
  -webkit-appearance: none;
}

/*
  1. Ensure date/time inputs have the same height when empty in iOS Safari.
  2. Ensure text alignment can be changed on date/time inputs in iOS Safari.
*/

::-webkit-date-and-time-value {
  min-height: 1lh; /* 1 */
  text-align: inherit; /* 2 */
}

/*
  Prevent height from changing on date/time inputs in macOS Safari when the input is set to \`display: block\`.
*/

::-webkit-datetime-edit {
  display: inline-flex;
}

/*
  Remove excess padding from pseudo-elements in date/time inputs to ensure consistent height across browsers.
*/

::-webkit-datetime-edit-fields-wrapper {
  padding: 0;
}

::-webkit-datetime-edit,
::-webkit-datetime-edit-year-field,
::-webkit-datetime-edit-month-field,
::-webkit-datetime-edit-day-field,
::-webkit-datetime-edit-hour-field,
::-webkit-datetime-edit-minute-field,
::-webkit-datetime-edit-second-field,
::-webkit-datetime-edit-millisecond-field,
::-webkit-datetime-edit-meridiem-field {
  padding-block: 0;
}

/*
  Center dropdown marker shown on inputs with paired \`<datalist>\`s in Chrome. (https://github.com/tailwindlabs/tailwindcss/issues/18499)
*/

::-webkit-calendar-picker-indicator {
  line-height: 1;
}

/*
  Remove the additional \`:invalid\` styles in Firefox. (https://github.com/mozilla/gecko-dev/blob/2f9eacd9d3d995c937b4251a5557d95d494c9be1/layout/style/res/forms.css#L728-L737)
*/

:-moz-ui-invalid {
  box-shadow: none;
}

/*
  Correct the inability to style the border radius in iOS Safari.
*/

button,
input:where([type='button'], [type='reset'], [type='submit']),
::file-selector-button {
  appearance: button;
}

/*
  Correct the cursor style of increment and decrement buttons in Safari.
*/

::-webkit-inner-spin-button,
::-webkit-outer-spin-button {
  height: auto;
}

/*
  Make elements with the HTML hidden attribute stay hidden by default.
*/

[hidden]:where(:not([hidden='until-found'])) {
  display: none !important;
}
`,"preflight.css":`/*
  1. Prevent padding and border from affecting element width. (https://github.com/mozdevs/cssremedy/issues/4)
  2. Remove default margins and padding
  3. Reset all borders.
*/

*,
::after,
::before,
::backdrop,
::file-selector-button {
  box-sizing: border-box; /* 1 */
  margin: 0; /* 2 */
  padding: 0; /* 2 */
  border: 0 solid; /* 3 */
}

/*
  1. Use a consistent sensible line-height in all browsers.
  2. Prevent adjustments of font size after orientation changes in iOS.
  3. Use a more readable tab size.
  4. Use the user's configured \`sans\` font-family by default.
  5. Use the user's configured \`sans\` font-feature-settings by default.
  6. Use the user's configured \`sans\` font-variation-settings by default.
  7. Disable tap highlights on iOS.
*/

html,
:host {
  line-height: 1.5; /* 1 */
  -webkit-text-size-adjust: 100%; /* 2 */
  tab-size: 4; /* 3 */
  font-family: --theme(
    --default-font-family,
    ui-sans-serif,
    system-ui,
    sans-serif,
    'Apple Color Emoji',
    'Segoe UI Emoji',
    'Segoe UI Symbol',
    'Noto Color Emoji'
  ); /* 4 */
  font-feature-settings: --theme(--default-font-feature-settings, normal); /* 5 */
  font-variation-settings: --theme(--default-font-variation-settings, normal); /* 6 */
  -webkit-tap-highlight-color: transparent; /* 7 */
}

/*
  1. Add the correct height in Firefox.
  2. Correct the inheritance of border color in Firefox. (https://bugzilla.mozilla.org/show_bug.cgi?id=190655)
  3. Reset the default border style to a 1px solid border.
*/

hr {
  height: 0; /* 1 */
  color: inherit; /* 2 */
  border-top-width: 1px; /* 3 */
}

/*
  Add the correct text decoration in Chrome, Edge, and Safari.
*/

abbr:where([title]) {
  -webkit-text-decoration: underline dotted;
  text-decoration: underline dotted;
}

/*
  Remove the default font size and weight for headings.
*/

h1,
h2,
h3,
h4,
h5,
h6 {
  font-size: inherit;
  font-weight: inherit;
}

/*
  Reset links to optimize for opt-in styling instead of opt-out.
*/

a {
  color: inherit;
  -webkit-text-decoration: inherit;
  text-decoration: inherit;
}

/*
  Add the correct font weight in Edge and Safari.
*/

b,
strong {
  font-weight: bolder;
}

/*
  1. Use the user's configured \`mono\` font-family by default.
  2. Use the user's configured \`mono\` font-feature-settings by default.
  3. Use the user's configured \`mono\` font-variation-settings by default.
  4. Correct the odd \`em\` font sizing in all browsers.
*/

code,
kbd,
samp,
pre {
  font-family: --theme(
    --default-mono-font-family,
    ui-monospace,
    SFMono-Regular,
    Menlo,
    Monaco,
    Consolas,
    'Liberation Mono',
    'Courier New',
    monospace
  ); /* 1 */
  font-feature-settings: --theme(--default-mono-font-feature-settings, normal); /* 2 */
  font-variation-settings: --theme(--default-mono-font-variation-settings, normal); /* 3 */
  font-size: 1em; /* 4 */
}

/*
  Add the correct font size in all browsers.
*/

small {
  font-size: 80%;
}

/*
  Prevent \`sub\` and \`sup\` elements from affecting the line height in all browsers.
*/

sub,
sup {
  font-size: 75%;
  line-height: 0;
  position: relative;
  vertical-align: baseline;
}

sub {
  bottom: -0.25em;
}

sup {
  top: -0.5em;
}

/*
  1. Remove text indentation from table contents in Chrome and Safari. (https://bugs.chromium.org/p/chromium/issues/detail?id=999088, https://bugs.webkit.org/show_bug.cgi?id=201297)
  2. Correct table border color inheritance in all Chrome and Safari. (https://bugs.chromium.org/p/chromium/issues/detail?id=935729, https://bugs.webkit.org/show_bug.cgi?id=195016)
  3. Remove gaps between table borders by default.
*/

table {
  text-indent: 0; /* 1 */
  border-color: inherit; /* 2 */
  border-collapse: collapse; /* 3 */
}

/*
  Use the modern Firefox focus style for all focusable elements.
*/

:-moz-focusring {
  outline: auto;
}

/*
  Add the correct vertical alignment in Chrome and Firefox.
*/

progress {
  vertical-align: baseline;
}

/*
  Add the correct display in Chrome and Safari.
*/

summary {
  display: list-item;
}

/*
  Make lists unstyled by default.
*/

ol,
ul,
menu {
  list-style: none;
}

/*
  1. Make replaced elements \`display: block\` by default. (https://github.com/mozdevs/cssremedy/issues/14)
  2. Add \`vertical-align: middle\` to align replaced elements more sensibly by default. (https://github.com/jensimmons/cssremedy/issues/14#issuecomment-634934210)
      This can trigger a poorly considered lint error in some tools but is included by design.
*/

img,
svg,
video,
canvas,
audio,
iframe,
embed,
object {
  display: block; /* 1 */
  vertical-align: middle; /* 2 */
}

/*
  Constrain images and videos to the parent width and preserve their intrinsic aspect ratio. (https://github.com/mozdevs/cssremedy/issues/14)
*/

img,
video {
  max-width: 100%;
  height: auto;
}

/*
  1. Inherit font styles in all browsers.
  2. Remove border radius in all browsers.
  3. Remove background color in all browsers.
  4. Ensure consistent opacity for disabled states in all browsers.
*/

button,
input,
select,
optgroup,
textarea,
::file-selector-button {
  font: inherit; /* 1 */
  font-feature-settings: inherit; /* 1 */
  font-variation-settings: inherit; /* 1 */
  letter-spacing: inherit; /* 1 */
  color: inherit; /* 1 */
  border-radius: 0; /* 2 */
  background-color: transparent; /* 3 */
  opacity: 1; /* 4 */
}

/*
  Restore default font weight.
*/

:where(select:is([multiple], [size])) optgroup {
  font-weight: bolder;
}

/*
  Restore indentation.
*/

:where(select:is([multiple], [size])) optgroup option {
  padding-inline-start: 20px;
}

/*
  Restore space after button.
*/

::file-selector-button {
  margin-inline-end: 4px;
}

/*
  Reset the default placeholder opacity in Firefox. (https://github.com/tailwindlabs/tailwindcss/issues/3300)
*/

::placeholder {
  opacity: 1;
}

/*
  Set the default placeholder color to a semi-transparent version of the current text color in browsers that do not
  crash when using \`color-mix(\u2026)\` with \`currentcolor\`. (https://github.com/tailwindlabs/tailwindcss/issues/17194)
*/

@supports (not (-webkit-appearance: -apple-pay-button)) /* Not Safari */ or
  (contain-intrinsic-size: 1px) /* Safari 17+ */ {
  ::placeholder {
    color: color-mix(in oklab, currentcolor 50%, transparent);
  }
}

/*
  Prevent resizing textareas horizontally by default.
*/

textarea {
  resize: vertical;
}

/*
  Remove the inner padding in Chrome and Safari on macOS.
*/

::-webkit-search-decoration {
  -webkit-appearance: none;
}

/*
  1. Ensure date/time inputs have the same height when empty in iOS Safari.
  2. Ensure text alignment can be changed on date/time inputs in iOS Safari.
*/

::-webkit-date-and-time-value {
  min-height: 1lh; /* 1 */
  text-align: inherit; /* 2 */
}

/*
  Prevent height from changing on date/time inputs in macOS Safari when the input is set to \`display: block\`.
*/

::-webkit-datetime-edit {
  display: inline-flex;
}

/*
  Remove excess padding from pseudo-elements in date/time inputs to ensure consistent height across browsers.
*/

::-webkit-datetime-edit-fields-wrapper {
  padding: 0;
}

::-webkit-datetime-edit,
::-webkit-datetime-edit-year-field,
::-webkit-datetime-edit-month-field,
::-webkit-datetime-edit-day-field,
::-webkit-datetime-edit-hour-field,
::-webkit-datetime-edit-minute-field,
::-webkit-datetime-edit-second-field,
::-webkit-datetime-edit-millisecond-field,
::-webkit-datetime-edit-meridiem-field {
  padding-block: 0;
}

/*
  Center dropdown marker shown on inputs with paired \`<datalist>\`s in Chrome. (https://github.com/tailwindlabs/tailwindcss/issues/18499)
*/

::-webkit-calendar-picker-indicator {
  line-height: 1;
}

/*
  Remove the additional \`:invalid\` styles in Firefox. (https://github.com/mozilla/gecko-dev/blob/2f9eacd9d3d995c937b4251a5557d95d494c9be1/layout/style/res/forms.css#L728-L737)
*/

:-moz-ui-invalid {
  box-shadow: none;
}

/*
  Correct the inability to style the border radius in iOS Safari.
*/

button,
input:where([type='button'], [type='reset'], [type='submit']),
::file-selector-button {
  appearance: button;
}

/*
  Correct the cursor style of increment and decrement buttons in Safari.
*/

::-webkit-inner-spin-button,
::-webkit-outer-spin-button {
  height: auto;
}

/*
  Make elements with the HTML hidden attribute stay hidden by default.
*/

[hidden]:where(:not([hidden='until-found'])) {
  display: none !important;
}
`,"tailwindcss/utilities.css":`@tailwind utilities;
`,"utilities.css":`@tailwind utilities;
`},Lo=`/* Studio's public theme options override these defaults on rendered pages. */\r
:root {\r
  --od-token-color-primary: var(--od-color-primary, #2563eb);\r
  --od-token-color-primary-text: var(--od-color-primary-text, var(--od-color-primary_text, #ffffff));\r
  --od-token-color-surface: var(--od-color-surface, #ffffff);\r
  --od-token-color-surface-alt: var(--od-color-surface-alt, var(--od-color-surface_alt, #f8fafc));\r
  --od-token-color-text: var(--od-color-text, var(--od-color-ink, #0f172a));\r
  --od-token-color-muted: var(--od-color-muted, #475569);\r
  --od-token-color-border: var(--od-color-border, #e2e8f0);\r
  --od-token-color-contrast: var(--od-color-contrast, #0f172a);\r
  --od-token-color-contrast-text: var(--od-color-contrast-text, var(--od-color-contrast_text, #f8fafc));\r
  --od-token-font-heading: var(--od-font-heading, var(--od-font-display, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif));\r
  --od-token-font-body: var(--od-font-body, var(--od-font-sans, ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif));\r
  --od-token-font-mono: var(--od-font-mono, ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono", "Courier New", monospace);\r
  --od-token-radius-card: var(--od-radius-card, var(--od-radius-lg, 0.75rem));\r
  --od-token-radius-button: var(--od-radius-button, var(--od-radius-md, 0.5rem));\r
  --od-token-primary: var(--od-token-color-primary);\r
  --od-token-accent: var(--od-color-accent, var(--od-token-color-primary));\r
  --od-token-surface: var(--od-token-color-surface);\r
  --od-token-surface-alt: var(--od-token-color-surface-alt);\r
  --od-token-text: var(--od-token-color-text);\r
  --od-token-muted: var(--od-token-color-muted);\r
  --od-token-border: var(--od-token-color-border);\r
  --od-token-contrast: var(--od-token-color-contrast);\r
  --od-token-contrast-text: var(--od-token-color-contrast-text);\r
  --od-token-container-narrow: var(--od-spacing-container-narrow, var(--od-spacing-container_narrow, 45rem));\r
  --od-token-container-boxed: var(--od-spacing-container-boxed, var(--od-spacing-container_boxed, var(--od-spacing-container, 76rem)));\r
  --od-token-container-wide: var(--od-spacing-container-wide, var(--od-spacing-container_wide, 92rem));\r
  --od-token-container-gutter: var(--od-spacing-container-gutter, var(--od-spacing-container_gutter, 1rem));\r
}\r
\r
@media (min-width: 640px) {\r
  :root {\r
    --od-token-container-gutter: var(--od-spacing-container-gutter, var(--od-spacing-container_gutter, 1.5rem));\r
  }\r
}\r
\r
@media (min-width: 1024px) {\r
  :root {\r
    --od-token-container-gutter: var(--od-spacing-container-gutter, var(--od-spacing-container_gutter, 2rem));\r
  }\r
}\r
\r
@theme inline {\r
  --color-od-primary: var(--od-token-color-primary);\r
  --color-od-primary-text: var(--od-token-color-primary-text);\r
  --color-od-surface: var(--od-token-color-surface);\r
  --color-od-surface-alt: var(--od-token-color-surface-alt);\r
  --color-od-text: var(--od-token-color-text);\r
  --color-od-muted: var(--od-token-color-muted);\r
  --color-od-border: var(--od-token-color-border);\r
  --color-od-contrast: var(--od-token-color-contrast);\r
  --color-od-contrast-text: var(--od-token-color-contrast-text);\r
  --font-od-heading: var(--od-token-font-heading);\r
  --font-od-body: var(--od-token-font-body);\r
  --font-od-mono: var(--od-token-font-mono);\r
}\r
\r
@layer base {\r
  body {\r
    background-color: var(--od-token-color-surface);\r
    font-family: var(--od-token-font-body);\r
    color: var(--od-token-color-text);\r
    overflow-wrap: anywhere;\r
  }\r
\r
  .od-section {\r
    background-color: var(--od-sec-bg, transparent);\r
  }\r
}\r
\r
@layer utilities {\r
  .rounded-od-card {\r
    border-radius: var(--od-token-radius-card);\r
  }\r
\r
  .rounded-od-btn {\r
    border-radius: var(--od-token-radius-button);\r
  }\r
}\r
\r
@layer components {\r
  .od-text-display {\r
    font-size: clamp(2.25rem, 4.5vw + 1rem, 4.5rem);\r
    line-height: 1.08;\r
    letter-spacing: -0.02em;\r
  }\r
\r
  .od-col-stretch > * {\r
    flex: 1 1 auto;\r
  }\r
\r
  .od-row.items-stretch > .od-column:not(.justify-center):not(.justify-end) > :is(.od-block-card, .od-block-testimonial, .od-block-pricing-card):only-child {\r
    height: 100%;\r
  }\r
\r
  .od-section-narrow,\r
  .od-section-boxed,\r
  .od-section-wide {\r
    padding-inline: var(--od-token-container-gutter);\r
  }\r
\r
  :is(.od-container, .od-section-narrow, .od-section-boxed, .od-section-wide)\r
    :is(.od-section-narrow, .od-section-boxed, .od-section-wide) {\r
    padding-inline: 0;\r
  }\r
\r
  .od-section-narrow > .od-section-inner,\r
  .od-section-boxed > .od-section-inner,\r
  .od-section-wide > .od-section-inner {\r
    margin-inline: auto;\r
  }\r
\r
  .od-section-narrow > .od-section-inner {\r
    max-width: var(--od-token-container-narrow);\r
  }\r
\r
  .od-section-boxed > .od-section-inner {\r
    max-width: var(--od-token-container-boxed);\r
  }\r
\r
  .od-section-wide > .od-section-inner {\r
    max-width: var(--od-token-container-wide);\r
  }\r
\r
  .od-container {\r
    width: 100%;\r
    margin-inline: auto;\r
    padding-inline: var(--od-token-container-gutter);\r
    max-width: calc(var(--od-token-container-boxed) + 2 * var(--od-token-container-gutter));\r
  }\r
\r
  /* Preflight deliberately resets prose elements. Keep defaults low-specificity inside\r
     @layer components so Tailwind utilities and theme stylesheets override without !important. */\r
  .od-prose {\r
    max-width: 100%;\r
    font-size: 1rem;\r
    line-height: 1.75;\r
    overflow-wrap: anywhere;\r
  }\r
  :where(.od-prose) :where(h1, h2, h3, h4) {\r
    margin-top: 1.5em;\r
    margin-bottom: .55em;\r
    color: inherit;\r
    font-family: var(--od-token-font-heading);\r
    font-weight: 700;\r
    line-height: 1.25;\r
  }\r
  :where(.od-prose) :where(h1) { font-size: 2.25rem; }\r
  :where(.od-prose) :where(h2) { font-size: 1.75rem; }\r
  :where(.od-prose) :where(h3) { font-size: 1.375rem; }\r
  :where(.od-prose) :where(h4) { font-size: 1.125rem; }\r
  :where(.od-prose) :where(p, ul, ol, pre, blockquote, table, dl, figure) { margin-block: 1em; }\r
  :where(.od-prose) :where(ul) { list-style-type: disc; padding-left: 1.5rem; }\r
  :where(.od-prose) :where(ol) { list-style-type: decimal; padding-left: 1.5rem; }\r
  :where(.od-prose) :where(li) { margin-block: .3em; }\r
  :where(.od-prose) :where(li > ul, li > ol) { margin-block: .4em; }\r
  :where(.od-prose) :where(blockquote) {\r
    border-left: 4px solid var(--od-token-color-primary);\r
    padding: .25rem 0 .25rem 1rem;\r
    color: color-mix(in srgb, currentColor 72%, transparent);\r
    font-style: italic;\r
  }\r
  :where(.od-prose) :where(pre) { overflow-x: auto; padding: 1rem; border-radius: .75rem; background: #0f172a; color: #f8fafc; }\r
  :where(.od-prose) :where(:not(pre) > code) { padding: .12em .35em; border-radius: .25rem; background: var(--od-token-color-surface-alt); }\r
  :where(.od-prose) :where(a:not([class~="bg-od-primary"]):not([class~="text-white"]):not([class~="no-underline"])) { color: var(--od-token-color-primary); text-decoration: underline; text-underline-offset: 2px; }\r
  :where(.od-prose) :where(a[class~="bg-od-primary"]) { color: #ffffff; text-decoration: none; }\r
  :where(.od-prose) :where(img) { max-width: 100%; height: auto; border-radius: .5rem; }\r
  :where(.od-prose) :where(figure > img) { margin-block: 0; }\r
  :where(.od-prose) :where(hr) { margin-block: 1.75rem; border-color: var(--od-token-color-border); }\r
  :where(.od-prose) :where(table) { width: 100%; border-collapse: collapse; }\r
  :where(.od-prose) :where(th, td) { border: 1px solid var(--od-token-color-border); padding: .6rem .8rem; text-align: left; }\r
  :where(.od-prose) :where(th) { background: var(--od-token-color-surface-alt); font-weight: 600; }\r
  :where(.od-prose) :where(dt) { margin-top: .75rem; font-weight: 600; }\r
  :where(.od-prose) :where(dd) { margin: .2rem 0 1rem; }\r
  :where(.od-prose) > :where(:first-child) { margin-top: 0; }\r
  :where(.od-prose) > :where(:last-child) { margin-bottom: 0; }\r
}\r
\r
/* Stretched card link keeps inner links, buttons, summaries and controls clickable above the overlay */\r
.od-block-card .od-card-body a,\r
.od-block-card .od-card-body button,\r
.od-block-card .od-card-body summary,\r
.od-block-card .od-card-body input,\r
.od-block-card .od-card-body select,\r
.od-block-card .od-card-body textarea,\r
.od-loop-card-linked :is(a,button,summary,input,select,textarea):not(.od-loop-stretched-link) {\r
  position: relative;\r
  z-index: 20;\r
}\r
\r
.od-loop-item-horizontal {\r
  display: grid;\r
  grid-template-columns: minmax(0, 1fr);\r
}\r
@media (min-width: 768px) {\r
  .od-loop-item-horizontal {\r
    grid-template-columns: minmax(180px, 280px) minmax(0, 1fr);\r
    align-items: start;\r
  }\r
}\r
\r
.od-brand-logo img {\r
  height: var(--od-brand-h, 36px);\r
  width: auto;\r
}\r
\r
.od-logo-strip-item img {\r
  height: var(--od-logo-h, 32px);\r
  width: auto;\r
}\r
\r
.od-responsive-grid {\r
  grid-template-columns: repeat(var(--od-cols, 1), minmax(0, 1fr));\r
}\r
\r
.od-star-filled {\r
  fill: currentColor;\r
}\r
\r
/* Tabs */\r
.od-tab[aria-selected="true"] {\r
  color: var(--od-token-color-primary);\r
}\r
.od-tabs-underline .od-tab[aria-selected="true"]::after {\r
  content: "";\r
  position: absolute;\r
  inset-inline: 0;\r
  inset-block-end: -1px;\r
  border-block-end: 2px solid var(--od-token-color-primary);\r
}\r
.od-tabs-pills .od-tab[aria-selected="true"],\r
.od-tabs-boxed .od-tab[aria-selected="true"] {\r
  background-color: var(--od-token-color-primary);\r
  color: var(--od-token-color-primary-text, #ffffff);\r
  border-radius: 0.5rem;\r
}\r
.od-tab:focus-visible {\r
  outline: 2px solid var(--od-token-color-primary);\r
  outline-offset: 2px;\r
}\r
.od-tab-panel {\r
  padding: 0;\r
  border: 0;\r
  margin: 0;\r
  background: transparent;\r
}\r
.od-tab-panel[hidden="until-found"] {\r
  content-visibility: hidden;\r
}\r
\r
/* Slider */\r
.od-slider-cols-1 { --od-spv: 1; }\r
.od-slider-cols-2 { --od-spv: 2; }\r
.od-slider-cols-3 { --od-spv: 3; }\r
.od-slider-cols-4 { --od-spv: 4; }\r
.od-slider-cols-5 { --od-spv: 5; }\r
.od-slider-cols-6 { --od-spv: 6; }\r
@media (min-width: 768px) {\r
  .md\\:od-slider-cols-1 { --od-spv: 1; }\r
  .md\\:od-slider-cols-2 { --od-spv: 2; }\r
  .md\\:od-slider-cols-3 { --od-spv: 3; }\r
  .md\\:od-slider-cols-4 { --od-spv: 4; }\r
  .md\\:od-slider-cols-5 { --od-spv: 5; }\r
  .md\\:od-slider-cols-6 { --od-spv: 6; }\r
}\r
@media (min-width: 1024px) {\r
  .lg\\:od-slider-cols-1 { --od-spv: 1; }\r
  .lg\\:od-slider-cols-2 { --od-spv: 2; }\r
  .lg\\:od-slider-cols-3 { --od-spv: 3; }\r
  .lg\\:od-slider-cols-4 { --od-spv: 4; }\r
  .lg\\:od-slider-cols-5 { --od-spv: 5; }\r
  .lg\\:od-slider-cols-6 { --od-spv: 6; }\r
}\r
.od-slider-track {\r
  display: flex;\r
  overflow-x: auto;\r
  scroll-snap-type: x mandatory;\r
  overscroll-behavior-x: contain;\r
  gap: var(--od-slider-gap, 16px);\r
  touch-action: manipulation;\r
  scrollbar-width: none;\r
}\r
.od-slider-track::-webkit-scrollbar {\r
  display: none;\r
}\r
@media (prefers-reduced-motion: no-preference) {\r
  .od-slider-track {\r
    scroll-behavior: smooth;\r
  }\r
}\r
.od-slider-parking .od-slider-track {\r
  overflow-x: hidden;\r
  scroll-snap-type: none;\r
  scroll-behavior: auto !important;\r
}\r
.od-slide {\r
  flex: 0 0 calc((100% - (var(--od-spv, 1) - 1) * var(--od-slider-gap, 16px)) / var(--od-spv, 1));\r
  scroll-snap-align: start;\r
  min-height: var(--od-slide-min-h, 0px); isolation: isolate;\r
}\r
[data-od-slider-spv="1"][data-od-slider-loop="true"] .od-slide {\r
  order: mod(calc(sibling-index() - 1 - var(--current, 0) + var(--children-count, sibling-count())), var(--children-count, sibling-count()));\r
}\r
.od-slider-controls {\r
  position: absolute;\r
  inset-block: 0;\r
  inset-inline: 0.5rem;\r
  display: flex;\r
  align-items: center;\r
  justify-content: space-between;\r
  z-index: 20;\r
}\r
.od-slider-btn,\r
.od-slider-autoplay-toggle {\r
  display: inline-flex;\r
  align-items: center;\r
  justify-content: center;\r
  min-width: 24px;\r
  min-height: 24px;\r
  padding: 0.375rem;\r
  border-radius: 9999px;\r
  border: 1px solid var(--od-token-color-border);\r
  background: color-mix(in srgb, var(--od-token-color-surface) 92%, transparent);\r
  color: var(--od-token-color-text);\r
  cursor: pointer;\r
}\r
.od-slider-btn:disabled {\r
  opacity: 0.4;\r
  cursor: not-allowed;\r
}\r
.od-slider-dot {\r
  width: 24px;\r
  height: 24px;\r
  padding: 6px;\r
  background: transparent;\r
  border: 0;\r
  cursor: pointer;\r
  display: inline-flex;\r
  align-items: center;\r
  justify-content: center;\r
}\r
.od-slider-dot::before {\r
  content: "";\r
  width: 10px;\r
  height: 10px;\r
  border-radius: 9999px;\r
  background: var(--od-token-color-border);\r
}\r
.od-slider-dot[aria-current="true"]::before {\r
  background: var(--od-token-color-primary);\r
  width: 18px;\r
}\r
.od-slider-autoplay-toggle {\r
  position: absolute;\r
  inset-block-end: 0.5rem;\r
  inset-inline-end: 0.5rem;\r
  z-index: 20;\r
  font-size: 0.75rem;\r
}\r
.od-slider-btn:focus-visible,\r
.od-slider-dot:focus-visible,\r
.od-slider-autoplay-toggle:focus-visible {\r
  outline: 2px solid var(--od-token-color-primary);\r
  outline-offset: 2px;\r
}\r
\r
/* Gallery Lightbox */\r
dialog.od-lightbox-dialog {\r
  margin: auto;\r
  border: 0;\r
  padding: 1rem;\r
  max-width: min(96vw, 1120px);\r
  max-height: 96dvh;\r
  background: transparent;\r
  color: #ffffff;\r
}\r
dialog[open].od-lightbox-dialog {\r
  display: flex;\r
  flex-direction: column;\r
  align-items: center;\r
  justify-content: center;\r
  gap: 0.75rem;\r
  position: relative;\r
}\r
dialog.od-lightbox-dialog:modal {\r
  overscroll-behavior: contain;\r
}\r
dialog.od-lightbox-dialog::backdrop {\r
  background: rgba(15, 23, 42, 0.82);\r
  overflow: hidden;\r
  overscroll-behavior: contain;\r
}\r
.od-lb-close,\r
.od-lb-nav {\r
  min-width: 36px;\r
  min-height: 36px;\r
  display: inline-flex;\r
  align-items: center;\r
  justify-content: center;\r
  border-radius: 9999px;\r
  background: rgba(15, 23, 42, 0.75);\r
  color: #ffffff;\r
  border: 1px solid rgba(255, 255, 255, 0.25);\r
  cursor: pointer;\r
}\r
.od-lb-close {\r
  position: fixed;\r
  inset-block-start: 1rem;\r
  inset-inline-end: 1rem;\r
}\r
\r
/* Social Share Copy Tip */\r
.od-copy-tip {\r
  opacity: 0;\r
  transition: opacity 0.15s ease;\r
}\r
button[data-copied] + .od-copy-tip,\r
button[data-failed] + .od-copy-tip {\r
  opacity: 1;\r
}\r
button[data-copied] .od-copy-icon { display: none; }\r
button[data-copied] .od-copied-icon { display: inline-block; }\r
\r
/* core/popup Top-Layer Modal & Drawers */\r
.od-popup-host:not([data-od-editable="1"]) {\r
  display: contents;\r
}\r
.od-popup-preview-chip {\r
  display: inline-flex;\r
  align-items: center;\r
  gap: 0.375rem;\r
  border-radius: 0.5rem;\r
  border: 1px dashed var(--od-token-color-border);\r
  background: var(--od-token-color-surface-alt);\r
  padding: 0.375rem 2.25rem 0.375rem 0.75rem;\r
  font-size: 0.75rem;\r
  color: var(--od-token-color-muted);\r
}\r
.od-popup-host[data-od-popup-preview-open="1"] {\r
  position: relative;\r
  z-index: 60;\r
}\r
dialog.od-popup-dialog {\r
  margin: 0;\r
  border: 0;\r
  padding: 0;\r
  background: transparent;\r
  max-width: 100vw;\r
  max-height: 100dvh;\r
  width: 100vw;\r
  height: 100dvh;\r
  color: inherit;\r
  opacity: 0;\r
  transition-property: opacity, transform, overlay, display;\r
  transition-duration: 0.2s;\r
  transition-behavior: allow-discrete;\r
}\r
dialog.od-popup-dialog[open] {\r
  display: flex;\r
  overscroll-behavior: contain;\r
}\r
.od-popup-host[data-od-editable="1"] dialog.od-popup-dialog[open] {\r
  position: fixed;\r
  inset: 0;\r
  z-index: 60;\r
  pointer-events: none;\r
}\r
dialog.od-popup-dialog[data-od-popup-pos="center"] { align-items: center; justify-content: center; padding: 1rem; }\r
dialog.od-popup-dialog[data-od-popup-pos="left"] { align-items: center; justify-content: flex-start; padding: 1rem; }\r
dialog.od-popup-dialog[data-od-popup-pos="right"] { align-items: center; justify-content: flex-end; padding: 1rem; }\r
dialog.od-popup-dialog[data-od-popup-pos="left"][data-od-popup-full-h="true"],\r
dialog.od-popup-dialog[data-od-popup-pos="right"][data-od-popup-full-h="true"] { align-items: stretch; padding: 0; }\r
dialog.od-popup-dialog[data-od-popup-pos="center"][data-od-popup-full-h="true"] { padding: 0; }\r
dialog.od-popup-dialog[data-od-popup-pos="top"] { align-items: flex-start; justify-content: center; }\r
dialog.od-popup-dialog[data-od-popup-pos="bottom"] { align-items: flex-end; justify-content: center; }\r
\r
.od-popup-surface {\r
  display: flex;\r
  flex-direction: column;\r
  width: min(var(--od-popup-w, 560px), calc(100vw - 2rem));\r
  max-height: min(90dvh, calc(100dvh - 2rem));\r
  overflow-y: auto;\r
  overscroll-behavior: contain;\r
  background-color: var(--od-popup-bg, var(--od-token-color-surface, #ffffff));\r
  box-shadow: 0 20px 25px -5px rgba(15, 23, 42, 0.15);\r
  pointer-events: auto;\r
}\r
dialog.od-popup-dialog[data-od-popup-pos="left"] .od-popup-surface,\r
dialog.od-popup-dialog[data-od-popup-pos="right"] .od-popup-surface {\r
  width: min(var(--od-popup-w, 360px), 92vw);\r
}\r
dialog.od-popup-dialog[data-od-popup-pos="top"] .od-popup-surface,\r
dialog.od-popup-dialog[data-od-popup-pos="bottom"] .od-popup-surface {\r
  width: 100vw;\r
  max-height: 85dvh;\r
}\r
dialog.od-popup-dialog[data-od-popup-full-h="true"] .od-popup-surface {\r
  height: 100%;\r
  min-height: 100dvh;\r
  max-height: 100dvh;\r
}\r
dialog.od-popup-dialog[data-od-popup-radius="none"] .od-popup-surface { border-radius: 0; }\r
dialog.od-popup-dialog[data-od-popup-radius="sm"] .od-popup-surface { border-radius: 0.125rem; }\r
dialog.od-popup-dialog[data-od-popup-radius="md"] .od-popup-surface { border-radius: 0.375rem; }\r
dialog.od-popup-dialog[data-od-popup-radius="lg"] .od-popup-surface { border-radius: 0.5rem; }\r
dialog.od-popup-dialog[data-od-popup-radius="xl"] .od-popup-surface { border-radius: 0.75rem; }\r
dialog.od-popup-dialog[data-od-popup-radius="2xl"] .od-popup-surface { border-radius: 1rem; }\r
dialog.od-popup-dialog[data-od-popup-radius="full"] .od-popup-surface { border-radius: 9999px; }\r
dialog.od-popup-dialog[data-od-popup-radius="theme"] .od-popup-surface { border-radius: var(--od-token-radius-card, 0.75rem); }\r
\r
dialog.od-popup-dialog::backdrop {\r
  opacity: 0;\r
  transition-property: opacity, overlay, display;\r
  transition-duration: 0.2s;\r
  transition-behavior: allow-discrete;\r
}\r
dialog.od-popup-dialog[data-od-popup-backdrop="dark"]::backdrop { background: rgba(15, 23, 42, 0.65); }\r
dialog.od-popup-dialog[data-od-popup-backdrop="blur"]::backdrop { background: rgba(15, 23, 42, 0.45); backdrop-filter: blur(4px); }\r
dialog.od-popup-dialog[data-od-popup-backdrop="light"]::backdrop { background: rgba(255, 255, 255, 0.75); }\r
dialog.od-popup-dialog[data-od-popup-backdrop="none"]::backdrop { background: transparent; }\r
\r
@media (prefers-reduced-motion: no-preference) {\r
  dialog.od-popup-dialog[data-od-popup-pos="left"] { transform: translateX(-100%); }\r
  dialog.od-popup-dialog[data-od-popup-pos="right"] { transform: translateX(100%); }\r
  dialog.od-popup-dialog[data-od-popup-pos="top"] { transform: translateY(-100%); }\r
  dialog.od-popup-dialog[data-od-popup-pos="bottom"] { transform: translateY(100%); }\r
  dialog.od-popup-dialog[data-od-popup-pos="center"] { transform: scale(0.96); }\r
}\r
dialog.od-popup-dialog[data-od-popup-pos]:is([open]):where(:not([data-closing])) {\r
  opacity: 1;\r
  transform: none;\r
}\r
dialog.od-popup-dialog:is([open]):where(:not([data-closing]))::backdrop {\r
  opacity: 1;\r
}\r
@starting-style {\r
  dialog.od-popup-dialog:is([open]):where(:not([data-closing])) { opacity: 0; }\r
  dialog.od-popup-dialog:is([open]):where(:not([data-closing]))::backdrop { opacity: 0; }\r
}\r
@media (prefers-reduced-motion: no-preference) {\r
  @starting-style {\r
    dialog.od-popup-dialog[data-od-popup-pos="left"]:is([open]):where(:not([data-closing])) { transform: translateX(-100%); }\r
    dialog.od-popup-dialog[data-od-popup-pos="right"]:is([open]):where(:not([data-closing])) { transform: translateX(100%); }\r
    dialog.od-popup-dialog[data-od-popup-pos="top"]:is([open]):where(:not([data-closing])) { transform: translateY(-100%); }\r
    dialog.od-popup-dialog[data-od-popup-pos="bottom"]:is([open]):where(:not([data-closing])) { transform: translateY(100%); }\r
    dialog.od-popup-dialog[data-od-popup-pos="center"]:is([open]):where(:not([data-closing])) { transform: scale(0.96); }\r
  }\r
}\r
@media (prefers-reduced-motion: reduce) {\r
  dialog.od-popup-dialog,\r
  dialog.od-popup-dialog::backdrop {\r
    transition-duration: 120ms;\r
    transform: none !important;\r
  }\r
}\r
.od-popup-close {\r
  position: sticky;\r
  align-self: flex-end;\r
  inset-block-start: 0.75rem;\r
  margin-inline-end: 0.75rem;\r
  flex-shrink: 0;\r
  min-width: 24px;\r
  min-height: 24px;\r
  padding: 0.25rem;\r
  display: inline-flex;\r
  align-items: center;\r
  justify-content: center;\r
  border-radius: 9999px;\r
  border: 1px solid var(--od-token-color-border);\r
  background: var(--od-token-color-surface);\r
  color: var(--od-token-color-text);\r
  cursor: pointer;\r
  z-index: 2;\r
}\r
@media (min-width: 768px) {\r
  dialog.od-popup-dialog[data-od-menu-drawer="1"][open] {\r
    display: none;\r
  }\r
}\r
\r
/* Token Gradient Surfaces */\r
.od-bg-grad-brand-soft {\r
  background-image: linear-gradient(135deg, color-mix(in srgb, var(--od-token-color-primary) 16%, transparent) 0%, transparent 65%);\r
}\r
.od-bg-grad-contrast-glow {\r
  background-image: radial-gradient(80% 60% at 50% 0%, color-mix(in srgb, var(--od-token-color-primary) 24%, transparent) 0%, transparent 70%);\r
}\r
.od-bg-grad-surface-fade {\r
  background-image: linear-gradient(180deg, var(--od-token-color-surface) 0%, var(--od-token-color-surface-alt) 100%);\r
}\r
.od-bg-grad-radial-spotlight {\r
  background-image: radial-gradient(60% 60% at 50% 45%, color-mix(in srgb, var(--od-token-color-primary) 18%, transparent) 0%, color-mix(in srgb, var(--od-token-color-surface-alt) 60%, transparent) 55%, transparent 100%);\r
}\r
\r
/* Pure CSS Marquee for core/logo-strip */\r
@keyframes od-marquee {\r
  from { transform: translateX(0); }\r
  to { transform: translateX(-50%); }\r
}\r
.od-marquee-viewport {\r
  overflow: hidden;\r
}\r
.od-marquee-track {\r
  display: flex;\r
  width: max-content;\r
  gap: 2.5rem;\r
  animation: od-marquee var(--od-marquee-dur, 28s) linear infinite;\r
  will-change: transform;\r
}\r
.od-marquee-slow { --od-marquee-dur: 42s; }\r
.od-marquee-normal { --od-marquee-dur: 28s; }\r
.od-marquee-fast { --od-marquee-dur: 18s; }\r
.od-marquee-viewport:hover .od-marquee-track,\r
.od-marquee-viewport:focus-within .od-marquee-track {\r
  animation-play-state: paused;\r
}\r
.od-marquee-group {\r
  display: flex;\r
  align-items: center;\r
  gap: 2.5rem;\r
  flex-shrink: 0;\r
}\r
@media (prefers-reduced-motion: reduce) {\r
  .od-marquee-track {\r
    animation: none !important;\r
    transform: none !important;\r
    width: auto;\r
    flex-wrap: wrap;\r
    justify-content: center;\r
  }\r
  .od-marquee-viewport [data-od-marquee-clone="1"] {\r
    display: none;\r
  }\r
}\r
\r
/* Progressive Scroll Reveal (Zero Reverse-FOUC) */\r
[data-od-reveal] {\r
  transition: opacity 0.55s cubic-bezier(0.22, 1, 0.36, 1), transform 0.55s cubic-bezier(0.22, 1, 0.36, 1);\r
}\r
[data-od-reveal][data-od-reveal-pending="1"] {\r
  opacity: 0;\r
}\r
[data-od-reveal="fade_up"][data-od-reveal-pending="1"] {\r
  transform: translateY(1.25rem);\r
}\r
[data-od-reveal="zoom_in"][data-od-reveal-pending="1"] { transform: scale(0.95); }\r
[data-od-reveal-delay="100"] { transition-delay: 100ms; }\r
[data-od-reveal-delay="200"] { transition-delay: 200ms; }\r
[data-od-reveal-delay="300"] { transition-delay: 300ms; }\r
@media (prefers-reduced-motion: reduce) {\r
  [data-od-reveal] {\r
    opacity: 1 !important;\r
    transform: none !important;\r
    transition: none !important;\r
  }\r
}`;var Zl='style[type="text/tailwindcss"]',st="data-od-tailwind-runtime",Jl=4,Ue=null,it=0,lt=Promise.resolve(),at="",ze=new Map;function Do(e){let t=2166136261;for(let o=0;o<e.length;o+=1)t^=e.charCodeAt(o),t=Math.imul(t,16777619);return`${e.length}:${(t>>>0).toString(16)}`}function Ql(e){return e.replace(/@import\s+["']tailwindcss["'][^;]*;/g,"").trim()}function Io(e){let t=e.map(Ql).filter(Boolean);return`@import "tailwindcss";
${Lo}
${t.join(`
`)}
`}function ea(){let e=document.querySelectorAll(Zl),t=[];return e.forEach(o=>{let n=(o.textContent??"").trim();n&&t.push(n)}),Io(t)}function na(e){let t=document.documentElement;if(!t)return!1;let o=!1,n=s=>{let i=s.getAttribute("class");if(!i)return;let u=i.trim().split(/\s+/);for(let c of u)c&&!e.has(c)&&(e.add(c),o=!0)};n(t);let r=t.getElementsByTagName("*");for(let s=0;s<r.length;s+=1)n(r[s]);return o}function Po(e){let t=e.replace(/^\.\//,"");return Rn[e]??Rn[t]??Rn[`tailwindcss/${t}`]??null}function ta(){let e=document.head??document.documentElement;if(!e)return null;let t=document.querySelector(`style[${st}="1"]`);if(!t){t=document.createElement("style"),t.setAttribute(st,"1");let o=e.querySelector('style#od-theme-tokens, link[rel="stylesheet"]');o?e.insertBefore(t,o):e.appendChild(t)}return t}async function oa(){if(typeof document>"u"||!document.documentElement)return;let e=ea(),t=Do(e),o=!1;if(!Ue||Ue.sourceKey!==t){let i=await Tn(e,{base:"/",loadStylesheet:async(u,c)=>{let d=Po(u);if(d===null)throw new Error(`Unsupported stylesheet import in offline Tailwind runtime: ${u}`);return{path:u,base:c||"/",content:d}}});Ue={sourceKey:t,candidates:new Set,build:i.build},o=!0}let n=na(Ue.candidates);if(!o&&!n&&at)return;let r=Ue.build(Array.from(Ue.candidates)),s=ta();s&&r!==at&&(s.textContent=r,at=r)}function Nn(){return lt=lt.then(()=>oa()).catch(e=>{console.warn("[opendash-tailwind-runtime] compile error:",e)}),lt}function ra(){if(it)return;it=(typeof requestAnimationFrame=="function"?requestAnimationFrame:t=>window.setTimeout(()=>t(0),16))(()=>{it=0,Nn()})}function ia(){let e=document.documentElement;if(!e||typeof MutationObserver>"u")return;new MutationObserver(o=>{for(let n of o)if(!(n.target instanceof Element&&n.target.getAttribute(st)==="1")){ra();return}}).observe(e,{subtree:!0,childList:!0,attributes:!0,attributeFilter:["class","type"],characterData:!0})}function la(e){let t=Do(e),o=ze.get(t);if(o)return ze.delete(t),ze.set(t,o),o;if(ze.size>=Jl){let r=ze.keys().next().value;r!==void 0&&ze.delete(r)}let n=Tn(e,{base:"/",loadStylesheet:async(r,s)=>{let i=Po(r);if(i===null)throw new Error(`Unsupported stylesheet import in offline Tailwind runtime: ${r}`);return{path:r,base:s||"/",content:i}}}).then(r=>r.build).catch(r=>{throw ze.delete(t),r});return ze.set(t,n),n}async function aa(e,t){let o=Io(e);return(await la(o))(t)}function sa(){if(typeof document>"u")return!1;let e=document.currentScript;return!!(e&&typeof e.getAttribute=="function"&&e.getAttribute("data-od-compiler-only")==="1")}typeof window<"u"&&(window.__odTailwindRuntime={rebuild:Nn,compileForMarkup:aa},sa()||(Nn(),document.readyState==="loading"&&document.addEventListener("DOMContentLoaded",()=>{Nn()}),ia()));})();
