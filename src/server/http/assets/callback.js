const body = document.body;
const seconds = Number(body.dataset.seconds || 0);
const target = body.dataset.console || "";
const next = document.querySelector("[data-next]");

function say(text) {
  if (next) {
    next.textContent = text;
  }
}

function leave() {
  window.close();
  window.setTimeout(() => {
    if (target !== "") {
      window.location.replace(target);
    } else {
      say("You can close this tab.");
    }
  }, 400);
}

if (seconds > 0) {
  let left = seconds;
  const where = target !== "" ? "Returning to the console" : "Closing this tab";
  say(`${where} in ${left}s`);
  const timer = window.setInterval(() => {
    left -= 1;
    if (left <= 0) {
      window.clearInterval(timer);
      say(target !== "" ? "Returning to the console" : "Closing this tab");
      leave();
      return;
    }
    say(`${where} in ${left}s`);
  }, 1000);
}
