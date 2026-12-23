const assert = require('node:assert/strict');
const { readFile } = require('node:fs/promises');
const { createServer } = require('node:http');
const { join } = require('node:path');
const { chromium } = require(process.env.GPUI_PLAYWRIGHT);

const [kind, variant, site] = process.argv.slice(2);

async function frames(page) {
    await page.evaluate(async () => {
        for (let frame = 0; frame < 4; frame++) {
            await new Promise(resolve => requestAnimationFrame(resolve));
        }
    });
}

async function probeSurface(page) {
    await page.waitForFunction(() => window.surfaceSamples?.some(sample => sample.texture?.[0] > 0));
    const initial = await page.evaluate(() => window.surfaceSamples.at(-1));
    assert.deepEqual(initial.canvas, [640, 360]);
    console.log('B3_INITIAL', JSON.stringify(initial));

    const resize = async (display, width, height) => page.evaluate(({ display, width, height }) => {
        const canvas = document.querySelector('canvas');
        return new Promise(resolve => {
            const observer = new ResizeObserver(([entry]) => {
                const bounds = [entry.contentRect.width, entry.contentRect.height];
                if (bounds[0] === width && bounds[1] === height) {
                    observer.disconnect();
                    resolve(bounds);
                }
            });
            observer.observe(canvas);
            window.surfaceSamples.length = 0;
            canvas.style.width = width ? width + 'px' : '640px';
            canvas.style.height = height ? height + 'px' : '360px';
            canvas.style.display = display;
        });
    }, { display, width, height });

    console.log('B3_COLLAPSE', JSON.stringify(await resize('none', 0, 0)));
    await frames(page);
    const hidden = await page.evaluate(() => window.surfaceSamples.slice());
    console.log('B3_COLLAPSED_TEXTURES', JSON.stringify(hidden));

    console.log('B3_RESTORE', JSON.stringify(await resize('block', 320, 240)));
    await page.waitForFunction(() => window.surfaceSamples.some(sample =>
        sample.texture?.[0] === 320 && sample.texture?.[1] === 240));
    const restored = await page.evaluate(() => window.surfaceSamples.find(sample =>
        sample.texture?.[0] === 320 && sample.texture?.[1] === 240));
    assert.deepEqual(restored.canvas, [320, 240]);
    assert.deepEqual(restored.backing, [320, 240]);
    console.log('B3_SWAPCHAIN', JSON.stringify({ hidden, restored }));

    assert.equal(hidden.length, 0, 'B3_ZERO_SIZE_ACQUIRED_TEXTURE');
}

async function probeCursor(page) {
    await page.locator('textarea').waitFor({ state: 'attached' });
    await page.waitForFunction(() => document.activeElement?.tagName === 'TEXTAREA');
    const sample = () => page.evaluate(() => {
        const canvas = document.querySelector('body > canvas');
        const link = document.getElementById('back');
        return [getComputedStyle(canvas).cursor, getComputedStyle(link).cursor];
    });

    await page.mouse.move(24, 32);
    await frames(page);
    const hovered = await sample();
    await page.keyboard.insertText('Hello');
    await page.waitForFunction(() => document.querySelector('textarea')?.value === 'Hello');
    await frames(page);
    const typing = await sample();
    await page.mouse.move(28, 32);
    await frames(page);
    const moved = await sample();
    console.log('K30_CURSORS', JSON.stringify({ hovered, typing, moved, input: 'Hello' }));
    assert.deepEqual([hovered, typing, moved], [['text', 'wait'], ['none', 'wait'], ['text', 'wait']],
        'K30_HOST_CURSOR_CHANGED');
}

async function run() {
    const injection = kind === 'K30' ? `<style>
        body { cursor: wait }
        body > canvas { cursor: crosshair }
        #back { cursor: inherit }
    </style>` : '';
    const index = (await readFile(join(site, 'index.html'), 'utf8'))
        .replace('</head>', injection + '</head>')
        .replace(/^[ \t]*<link data-trunk[^\n]+\n/gm, '')
        .replace(' data-trunk type="module"', ' type="module"');
    const route = kind === 'B3' ? '/hello-world' : '/input';
    const module = route.slice(1);
    const files = new Map([
        [route, ['text/html', index]],
        ['/gallery.js', ['text/javascript', await readFile(join(site, 'gallery.js'))]],
        [route + '.js', ['text/javascript', await readFile(join(site, module + '.js'))]],
        [route + '_bg.wasm', ['application/wasm', await readFile(join(site, module + '_bg.wasm'))]],
        ['/favicon.ico', ['image/x-icon', '']],
    ]);
    const server = createServer((request, response) => {
        const pathname = new URL(request.url, 'http://127.0.0.1').pathname;
        const entry = files.get(pathname);
        if (!entry) {
            response.writeHead(404).end();
            return;
        }
        response.writeHead(200, {
            'Content-Type': entry[0],
            'Cross-Origin-Opener-Policy': 'same-origin',
            'Cross-Origin-Embedder-Policy': 'require-corp',
        }).end(entry[1]);
    });
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
    const origin = 'http://127.0.0.1:' + server.address().port;
    let browser;
    try {
        browser = await chromium.launch({
            executablePath: process.env.CHROME_BINARY,
            headless: true,
            args: [
                '--enable-unsafe-swiftshader', '--disable-background-networking', '--disable-dev-shm-usage',
                ...(kind === 'B3'
                    ? ['--use-angle=vulkan', '--enable-features=Vulkan', '--enable-unsafe-webgpu']
                    : ['--use-gl=angle', '--use-angle=swiftshader']),
            ],
        });
        const context = await browser.newContext({
            viewport: kind === 'B3' ? { width: 640, height: 360 } : { width: 1280, height: 900 },
            deviceScaleFactor: 1,
        });
        await context.route('**/*', route =>
            new URL(route.request().url()).origin === origin ? route.continue() : route.abort());
        const page = await context.newPage();
        page.setDefaultTimeout(15000);
        const pageErrors = [];
        page.on('pageerror', error => {
            pageErrors.push(error.message);
            console.log('PAGEERROR', error.message);
        });
        page.on('console', message => {
            if (message.type() === 'warning' || message.type() === 'error') {
                console.log('BROWSER', message.type(), message.text());
            }
        });
        if (kind === 'K30') {
            await page.addInitScript(() => Object.defineProperty(navigator, 'gpu', { value: undefined }));
        }
        if (kind === 'B3') {
            await page.addInitScript(() => {
                window.surfaceSamples = [];
                const proto = globalThis.GPUCanvasContext?.prototype;
                if (!proto) return;
                const acquire = proto.getCurrentTexture;
                proto.getCurrentTexture = function () {
                    const canvas = this.canvas;
                    const bounds = canvas.getBoundingClientRect();
                    const sample = {
                        canvas: [bounds.width, bounds.height],
                        backing: [canvas.width, canvas.height],
                    };
                    window.surfaceSamples.push(sample);
                    const texture = acquire.call(this);
                    sample.texture = [texture.width, texture.height];
                    return texture;
                };
            });
        }
        console.log('BROWSER_SESSION', JSON.stringify({ kind, variant, chromium: browser.version(), route, origin }));
        await page.goto(origin + route + (kind === 'B3' ? '?backend=webgpu' : '?backend=webgl'), { waitUntil: 'domcontentloaded' });
        await page.waitForFunction(() => !!window.wasmBindings || document.getElementById('status')?.getAttribute('role') === 'alert');
        assert.equal(await page.evaluate(() => !!window.wasmBindings), true,
            await page.locator('#status').textContent());
        assert.equal(await page.evaluate(() => crossOriginIsolated), true);

        let regression;
        try {
            if (kind === 'B3') await probeSurface(page);
            else await probeCursor(page);
        } catch (error) {
            regression = error;
        }
        assert.deepEqual(pageErrors, []);
        if (regression) throw regression;
    } finally {
        await browser?.close();
        await new Promise(resolve => server.close(resolve));
    }
}
run().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
