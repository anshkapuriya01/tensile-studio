ObjC.import('PDFKit');
ObjC.import('AppKit');
// Renders the first pages of a PDF to PNG files: osascript -l JavaScript pdfpages.js <pdf> <out dir> <max pages> <width>
// Prints the document's page count.
function run(argv) {
    var d = $.PDFDocument.alloc.initWithURL($.NSURL.fileURLWithPath(argv[0]));
    if (!d || d.isNil()) return "0";
    var out = argv[1], maxp = parseInt(argv[2]), w = parseFloat(argv[3]);
    var n = Math.min(d.pageCount, maxp);
    for (var i = 0; i < n; i++) {
        var p = d.pageAtIndex(i);
        var b = p.boundsForBox($.kPDFDisplayBoxMediaBox);
        var h = w * b.size.height / b.size.width;
        var img = p.thumbnailOfSizeForBox($.NSMakeSize(w, h), $.kPDFDisplayBoxMediaBox);
        var rep = $.NSBitmapImageRep.imageRepWithData(img.TIFFRepresentation);
        var png = rep.representationUsingTypeProperties($.NSBitmapImageFileTypePNG, $());
        png.writeToFileAtomically(out + '/page-' + (i + 1) + '.png', true);
    }
    return String(d.pageCount);
}
