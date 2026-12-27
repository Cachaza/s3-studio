import AppKit
// Render at each native pixel size to keep the silhouette sharp.
for n in [16,32,128,256,512] {
    for scale in [1,2] {
        let w=n*scale
        let image=NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:w,pixelsHigh:w,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
        NSGraphicsContext.current=NSGraphicsContext(bitmapImageRep:image)
        let ctx=NSGraphicsContext.current!.cgContext
        let f=CGFloat(w)/100
        ctx.scaleBy(x:f,y:f)
        NSColor(srgbRed:0.16,green:0.35,blue:0.88,alpha:1).setFill()
        NSBezierPath(roundedRect:NSRect(x:7,y:7,width:86,height:86),xRadius:21,yRadius:21).fill()
        let shape=NSBezierPath()
        shape.move(to:NSPoint(x:20,y:39))
        shape.curve(to:NSPoint(x:36,y:68),controlPoint1:NSPoint(x:22,y:57),controlPoint2:NSPoint(x:24,y:70))
        shape.line(to:NSPoint(x:64,y:68))
        shape.curve(to:NSPoint(x:80,y:39),controlPoint1:NSPoint(x:76,y:70),controlPoint2:NSPoint(x:78,y:57))
        shape.curve(to:NSPoint(x:61,y:40),controlPoint1:NSPoint(x:82,y:24),controlPoint2:NSPoint(x:72,y:26))
        shape.line(to:NSPoint(x:39,y:40))
        shape.curve(to:NSPoint(x:20,y:39),controlPoint1:NSPoint(x:28,y:26),controlPoint2:NSPoint(x:18,y:24))
        NSColor.white.setFill()
        shape.fill()
        NSColor(srgbRed:0.1,green:0.14,blue:0.22,alpha:1).setFill()
        for rect in [NSRect(x:29,y:51,width:16,height:5),NSRect(x:34.5,y:45.5,width:5,height:16)]{ NSBezierPath(roundedRect:rect,xRadius:1,yRadius:1).fill() }
        for xy in [(57,47),(65,55)]{NSBezierPath(ovalIn:NSRect(x:xy.0,y:xy.1,width:6,height:6)).fill()}
        NSGraphicsContext.current=nil
        let suffix=scale==1 ? "" : "@2x"
        try image.representation(using:.png,properties:[:])!.write(to:URL(fileURLWithPath:"target/Studio.iconset/icon_\(n)x\(n)\(suffix).png"))
    }
}
