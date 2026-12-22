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

  // Each diagram keeps its source, so it can be drawn again when the reader
  // switches between a light and a dark theme of the book.
  var diagrams = blocks.map(function (code) {
    return { source: code.textContent, node: code.parentElement };
  });
  var drawnDark = null;
  var drawCount = 0;

  function drawAll() {
    var dark = darkTheme();
    if (dark === drawnDark) {
      return;
    }
    drawnDark = dark;
    var mermaid = window.mermaid;
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      theme: dark ? "dark" : "default",
    });
    diagrams.forEach(function (diagram, index) {
      drawCount += 1;
      mermaid
        .render("book-mermaid-" + index + "-" + drawCount, diagram.source)
        .then(function (result) {
          var figure = document.createElement("div");
          figure.className = "mermaid";
          figure.innerHTML = result.svg;
          diagram.node.replaceWith(figure);
          diagram.node = figure;
        })
        .catch(function (error) {
          // What is shown stays: the code block, or the diagram drawn before.
          console.warn("Mermaid diagram " + index + " was not drawn:", error);
        });
    });
  }

  function watchTheme() {
    new MutationObserver(drawAll).observe(document.documentElement, {
      attributes: true,
      attributeFilter: ["class"],
    });
  }

  var script = document.createElement("script");
  script.src = SOURCE;
  script.integrity = INTEGRITY;
  script.crossOrigin = "anonymous";
  script.referrerPolicy = "no-referrer";
  script.onload = function () {
    drawAll();
    watchTheme();
  };
  document.head.appendChild(script);
})();
