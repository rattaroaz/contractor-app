const portal = document.currentScript?.dataset?.portal || "";
const csrf = document.cookie.split("; ").find((row) => row.startsWith("csrf="))?.split("=")[1] || "";

async function api(path, options = {}) {
  const headers = Object.assign({ "content-type": "application/json", "x-csrf-token": csrf }, options.headers || {});
  const response = await fetch(path, Object.assign({ credentials: "same-origin" }, options, { headers }));
  return response.json();
}

async function boot() {
  if (portal === "crew") {
    const data = await api("/portal/api/crew/today");
    const list = document.getElementById("assignments");
    (data.assignments || []).forEach((job) => {
      const item = document.createElement("li");
      item.textContent = `${job.job_number || ""} ${job.name || ""}`.trim();
      list.appendChild(item);
    });
    document.getElementById("clock-form")?.addEventListener("submit", async (event) => {
      event.preventDefault();
      const form = new FormData(event.target);
      await api("/portal/api/crew/clock", { method: "POST", body: JSON.stringify(Object.fromEntries(form)) });
      document.getElementById("status").textContent = "Clock in submitted";
    });
    document.getElementById("log-form")?.addEventListener("submit", async (event) => {
      event.preventDefault();
      await api("/portal/api/crew/log", { method: "POST", body: JSON.stringify({ notes: "daily log" }) });
      document.getElementById("status").textContent = "Daily log submitted";
    });
  }
  if (portal === "client") {
    const data = await api("/portal/api/client/home");
    const proposals = document.getElementById("proposals");
    (data.proposals || []).forEach((row) => {
      const item = document.createElement("li");
      item.textContent = row.title || row.id;
      proposals.appendChild(item);
    });
    const invoices = document.getElementById("invoices");
    (data.invoices || []).forEach((row) => {
      const item = document.createElement("li");
      const link = (data.payment_links || []).find((pay) => pay.invoice_id === row.id);
      item.textContent = `${row.invoice_number || row.id} ${link ? link.url : ""}`.trim();
      invoices.appendChild(item);
    });
  }
  if (portal === "sub") {
    const data = await api("/portal/api/sub/home");
    const list = document.getElementById("work-orders");
    (data.work_orders || []).forEach((row) => {
      const item = document.createElement("li");
      item.textContent = `${row.id} prices masked`;
      list.appendChild(item);
    });
  }
}

if ("serviceWorker" in navigator) {
  navigator.serviceWorker.register("/portal/sw.js").catch(() => {});
}
boot().catch(() => {});
