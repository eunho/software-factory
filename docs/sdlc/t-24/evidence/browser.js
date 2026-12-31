const base = 'http://127.0.0.1:' + process.argv[2] + '/';
async function check(route, pattern) {
  await one.go(base + route);
  const text = await one.run('main.innerText');
  console.log(route || 'Home',text.split('\n').filter(x=>/limit|paused|next try|End the pause|locked/.test(x)).join('\n'));
  if (!pattern.test(text) || text.includes('SECRET-TEXT')) throw Error('page check failed');
  return text;
}
try {
  const home = await check('',/both harnesses are paused/);
  if (!/Waits for claude-code/.test(home) || !/not known, next try/.test(home) || home.includes('End the pause')) throw Error('locked Home');
  await check('#/work/demo/t-1',/Waits for claude-code/);
  await check('#/work/demo/t-1/runs',/Stopped by a usage limit. This is no try/);
  await one.run("localStorage.setItem('factory-key',"+JSON.stringify(process.env.TEST_KEY)+")");
  await check('',/End the pause/);
  await one.press("button('End the pause',[...main.querySelectorAll('.card.paused')].find(e=>e.innerText.includes('codex')))");
  if(await one.until("!words().includes('both harnesses are paused')")!==true) throw Error('resume failed');
  console.log('Codex pause ended');
} finally {socket.close(); chrome.kill();}
