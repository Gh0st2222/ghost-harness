export default async (t) => { await t.size(1100, 800); await t.shot('f1-connect'); await t.click('Other'); await t.shot('f2-other'); };
