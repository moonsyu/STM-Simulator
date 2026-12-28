// The icons of the shell and its icon buttons.
const ICON={
 explorer:'M4 3h7l2 2h7v14H4z M4 8h16',
 parts:'M7 4h10v6H7z M4 14h6v6H4z M14 14h6v6h-6z M12 10v4 M7 14v-2h10v2',
 examples:'M8 4C6 4 6 5.5 6 7v2.5C6 11 5 12 4 12c1 0 2 1 2 2.5V17c0 1.5 0 3 2 3 M16 4c2 0 2 1.5 2 3v2.5c0 1.5 1 2.5 2 2.5-1 0-2 1-2 2.5V17c0 1.5 0 3-2 3',
 board:'M6 6h12v12H6z M9 3v3 M15 3v3 M9 18v3 M15 18v3 M3 9h3 M3 15h3 M18 9h3 M18 15h3 M10 10h4v4h-4z',
 debug:'M8 5l11 7-11 7z M4 4v16',
 docs:'M3 5.5C5.5 4.5 8.5 4.6 12 6.5c3.5-1.9 6.5-2 9-1V19c-2.5-1-5.5-.9-9 1-3.5-1.9-6.5-2-9-1z M12 6.5V20',
 settings:'M12 8.5a3.5 3.5 0 1 0 0 7a3.5 3.5 0 1 0 0-7z M12 2v3 M12 19v3 M2 12h3 M19 12h3 M4.9 4.9l2.1 2.1 M17 17l2.1 2.1 M4.9 19.1L7 17 M17 7l2.1-2.1',
 sidebar:'M3 4h18v16H3z M9 4v16',panel:'M3 4h18v16H3z M3 14h18',aux:'M3 4h18v16H3z M15 4v16',
 split:'M3 4h18v16H3z M12 4v16',rotate:'M4 12a8 8 0 0 1 14-5 M18 3v4h-4 M20 12a8 8 0 0 1-14 5 M6 21v-4h4',swap:'M7 7h12l-3-3 M17 17H5l3 3',max:'M4 9V4h5 M15 4h5v5 M20 15v5h-5 M9 20H4v-5',
 close:'M6 6l12 12 M18 6L6 18',popout:'M14 4h6v6 M20 4l-8 8 M18 14v6H4V6h6',more:'M6 12h.01 M12 12h.01 M18 12h.01',bell:'M6 16V11a6 6 0 0 1 12 0v5l2 2H4z M10 20h4'
};
export const icon=(name,size=20)=>`<svg viewBox="0 0 24 24" width="${size}" height="${size}" aria-hidden="true" class="icon"><path d="${ICON[name]}" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/></svg>`;

export function button(id,label,iconName,title){const b=document.createElement('button');b.type='button';if(id)b.id=id;b.className='icon-button';b.innerHTML=icon(iconName,16);b.title=title||label;b.setAttribute('aria-label',label);return b;}
