// Broken code is reported right after the edit, type errors come from the project's compiler, and old mistakes stay out of it.
import { cpSync, existsSync, mkdirSync, writeFileSync } from 'node:fs';
export default async (t) => {
  const ts = 'app/ui/node_modules/typescript';
  if (!existsSync(ts)) return t.check('TypeScript is installed in app/ui', false);
  cpSync(ts, `${t.project}/node_modules/typescript`, { recursive: true });
  mkdirSync(`${t.project}/src`);
  writeFileSync(`${t.project}/tsconfig.json`, '{ "compilerOptions": { "strict": true, "noEmit": true, "types": [] }, "include": ["src"] }');
  writeFileSync(`${t.project}/src/tide.ts`, "export function tide(port: string): number {\n  return port.length;\n}\nexport const wide: number = 'was wrong before';\n");
  await t.size(1360, 860);
  await t.type('[errors] Let the tide know the day'); await t.key('Enter');
  await t.until("document.querySelector('.chat').textContent.includes('Now the clock passes the day too.')", 90000);
  await t.until("document.querySelector('footer')");
  await t.js("[...document.querySelectorAll('.chat [aria-expanded=false]')].forEach(b => /edit|change|step/i.test(b.textContent) && b.click())"); await t.sleep(300);
  const notes = await t.js("[...document.querySelectorAll('.step .note')].map(e => e.textContent)");
  t.check('steps show their new errors: ' + notes, notes.filter((n) => n === '1 new error').length === 2);
  await t.js("[...document.querySelectorAll('.step')].filter(s => s.querySelector('.note')).forEach(s => s.querySelector('.errs') || s.querySelector('.line').click())"); await t.sleep(200);
  await t.js("document.querySelector('.errs')?.scrollIntoView({block:'center'})"); await t.shot('e1-errors');
  t.check('an open step lists them', (await t.js("[...document.querySelectorAll('.errs')].map(e => e.textContent).join()")).includes('never closed'));
};
