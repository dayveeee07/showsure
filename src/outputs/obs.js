const slide = document.getElementById('slide');
const text = document.getElementById('text');
const reference = document.getElementById('reference');
const overlay = document.getElementById('overlay');
const overlayName = document.getElementById('name');
const subtitle = document.getElementById('subtitle');
const image = document.getElementById('image');
const video = document.getElementById('video');

let previous = '';
let lastResponse = Date.now();
let countdownDeadline = null;

function fitText() {
    text.style.removeProperty('font-size');
    if (slide.hidden) return;
    const maxHeight = innerHeight * (document.body.classList.contains('fullscreen') ? 0.7 : 0.56);
    let size = parseFloat(getComputedStyle(text).fontSize);
    while ((text.scrollHeight > maxHeight || text.scrollWidth > text.clientWidth) && size > 8) {
        size *= 0.9;
        text.style.fontSize = `${size}px`;
    }
}

function tick() {
    if (countdownDeadline === null) return;
    const seconds = Math.max(0, Math.ceil((countdownDeadline - Date.now()) / 1000));
    text.textContent = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`;
}

function showVideo(cue) {
    video.hidden = !cue;
    if (!cue) {
        if (video.hasAttribute('src')) {
            video.pause();
            video.removeAttribute('src');
            video.load();
        }
        return;
    }
    if (video.getAttribute('src') !== cue.url) {
        video.onloadedmetadata = () => {
            const elapsed = Math.max(0, (Date.now() - cue.started_ms) / 1000);
            if (Number.isFinite(video.duration) && elapsed >= video.duration) {
                video.currentTime = Math.max(0, video.duration - 0.04);
                return;
            }
            video.currentTime = elapsed;
            video.play().catch(() => {});
        };
        video.setAttribute('src', cue.url);
    }
}

function render(state) {
    const cue = state.cue;
    const graphic = state.overlay;
    document.body.classList.toggle('fullscreen', state.fullscreen);
    document.body.classList.toggle('with-overlay', !!graphic);
    slide.hidden = cue?.kind !== 'text' && cue?.kind !== 'countdown';
    overlay.hidden = !graphic;
    overlayName.textContent = graphic?.text || '';
    subtitle.textContent = graphic?.subtitle || '';
    countdownDeadline = cue?.kind === 'countdown' ? cue.deadline_ms : null;
    text.textContent = cue?.kind === 'text' ? cue.text : '';
    reference.textContent = cue?.kind === 'text' ? cue.reference || '' : '';
    image.hidden = cue?.kind !== 'image';
    if (image.hidden) image.removeAttribute('src');
    else if (image.getAttribute('src') !== cue.url) image.setAttribute('src', cue.url);
    showVideo(cue?.kind === 'video' ? cue : null);
    tick();
    fitText();
}

async function poll() {
    try {
        const controller = new AbortController();
        const timeout = setTimeout(() => controller.abort(), 800);
        let snapshot;
        try {
            const response = await fetch('/state', { cache: 'no-store', signal: controller.signal });
            if (!response.ok) throw new Error('Could not read state');
            snapshot = await response.text();
        } finally {
            clearTimeout(timeout);
        }
        if (previous !== snapshot) {
            render(JSON.parse(snapshot));
            previous = snapshot;
        }
        lastResponse = Date.now();
    } catch {
        if (previous && Date.now() - lastResponse > 1100) {
            render({ fullscreen: false, cue: null, overlay: null });
            previous = '';
        }
    } finally {
        setTimeout(poll, 110);
    }
}

addEventListener('resize', fitText);
setInterval(tick, 200);
poll();
