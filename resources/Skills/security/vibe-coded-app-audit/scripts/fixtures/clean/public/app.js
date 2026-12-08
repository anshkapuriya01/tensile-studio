const name = new URLSearchParams(location.search).get("name");
document.getElementById("greet").textContent = `Hello ${name}`;
