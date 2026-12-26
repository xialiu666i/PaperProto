import UIKit
import Vision

enum SmartCrop {
    // 把主体的归一化中心换算成可移动裁剪区的起点，Vision 的纵轴从下往上。
    static func focus(_ photo:PaperPhoto, size:CGSize) async throws -> Double {
        guard let url=photo.fullURL, size.height>0, size.width>0 else {throw URLError(.badURL)}
        let data=try await ImageLoader.shared.downloadData(for:url)
        let observation=try await GenerateAttentionBasedSaliencyImageRequest().perform(on:data)
        guard let box=observation.salientObjects.first?.boundingBox.cgRect else {return 0.5}
        let relative=photo.aspectRatio*size.height/size.width
        let visible=min(relative,1/relative)
        guard visible<0.999 else{return 0.5}
        let center=relative>1 ? box.midX : 1-box.midY
        return min(1,max(0,(center-visible/2)/(1-visible)))
    }

    // 保留前景在原画布中的位置，预览沿用底图的裁切变换。缩小后再分割，限制峰值内存。
    static func foreground(_ photo: PaperPhoto) async throws -> UIImage {
        guard let url = photo.fullURL else { throw URLError(.badURL) }
        let data = try await ImageLoader.shared.downloadData(for: url)
        return try await Task.detached(priority: .userInitiated) {
            let options: [CFString: Any] = [
                kCGImageSourceCreateThumbnailFromImageAlways: true,
                kCGImageSourceCreateThumbnailWithTransform: true,
                kCGImageSourceThumbnailMaxPixelSize: 2048
            ]
            guard let input = CGImageSourceCreateWithData(data as CFData, nil),
                  let image = CGImageSourceCreateThumbnailAtIndex(input, 0, options as CFDictionary) else {
                throw URLError(.cannotDecodeContentData)
            }
            let handler = VNImageRequestHandler(cgImage: image, options: [:])
            let request = VNGenerateForegroundInstanceMaskRequest()
            try handler.perform([request])
            guard let observation = request.results?.first, !observation.allInstances.isEmpty else {
                throw URLError(.resourceUnavailable)
            }
            let pixels = try observation.generateMaskedImage(
                ofInstances: observation.allInstances, from: handler, croppedToInstancesExtent: false)
            let layer = CIImage(cvPixelBuffer: pixels)
            guard let cgImage = CIContext().createCGImage(layer, from: layer.extent) else {
                throw URLError(.cannotDecodeContentData)
            }
            print("[岚屿] 已生成锁屏预览前景")
            return UIImage(cgImage: cgImage)
        }.value
    }

    static func render(_ source:Data, size:CGSize, focus:Double) async throws -> Data {
        try await Task.detached(priority:.userInitiated) {
            let options:[CFString:Any]=[
                kCGImageSourceCreateThumbnailFromImageAlways:true,
                kCGImageSourceCreateThumbnailWithTransform:true,
                kCGImageSourceThumbnailMaxPixelSize:6144
            ]
            guard let input=CGImageSourceCreateWithData(source as CFData,nil),
                  let image=CGImageSourceCreateThumbnailAtIndex(input,0,options as CFDictionary),
                  size.width>0,size.height>0 else {throw URLError(.cannotDecodeContentData)}
            let ratio=size.width/size.height
            let w=min(CGFloat(image.width),CGFloat(image.height)*ratio)
            let h=min(CGFloat(image.height),CGFloat(image.width)/ratio)
            let rect=CGRect(x:(CGFloat(image.width)-w)*focus,y:(CGFloat(image.height)-h)*focus,width:w,height:h)
            guard let result=image.cropping(to:rect),let data=UIImage(cgImage:result).jpegData(compressionQuality:0.96) else {
                throw URLError(.cannotDecodeContentData)
            }
            return data
        }.value
    }
}
