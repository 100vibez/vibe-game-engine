// Draws the Mermaid diagrams of a page of the book.
//
// Pages that have a ```mermaid block load one pinned Mermaid build from a CDN.
// The browser checks it against its Subresource Integrity hash before it runs.
// Without network, or if the hash does not match, the diagram stays the code
// block that it is written as. Other pages load nothing.
//
// To move to another version, take dist/mermaid.min.js from the npm package,
// check the package against the integrity value in the npm registry, and put
// the new version and the sha384 of the file below.
(function () {
  "use strict";

  var VERSION = "12.4.1";
  var SOURCE = "https://cdn.jsdelivr.net/npm/mermaid@" + VERSION + "/dist/mermaid.min.js";
  var INTEGRITY = "sha384-z0cuOi4jvuyyFKlaE/uufTDT1IuX+FasUgwIYWcQpTQbzihEruzZs4waB7YMxREO";
  var DARK_THEMES = ["coal", "navy", "ayu"];

  var blocks = Array.prototype.slice.call(
    document.querySelectorAll("pre > code.language-mermaid")
  );
  if (blocks.length === 0) {
    return;
  }

  function darkTheme() {
    var classes = document.documentElement.classList;
    return DARK_THEMES.some(function (name) {
      return classes.contains(name);
    });
  }

  function drawAll() {
    var mermaid = window.mermaid;
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      theme: darkTheme() ? "dark" : "default",
    });
    blocks.forEach(function (code, index) {
      var pre = code.parentElement;
      mermaid
        .render("book-mermaid-" + index, code.textContent)
        .then(function (result) {
          var figure = document.createElement("div");
          figure.className = "mermaid";
          figure.innerHTML = result.svg;
          pre.replaceWith(figure);
        })
        .catch(function (error) {
          // The code block stays; the reader still sees the diagram's source.
          console.warn("Mermaid diagram " + index + " was not drawn:", error);
        });
    });
  }

  var script = document.createElement("script");
  script.src = SOURCE;
  script.integrity = INTEGRITY;
  script.crossOrigin = "anonymous";
  script.referrerPolicy = "no-referrer";
  script.onload = drawAll;
  document.head.appendChild(script);
})();
