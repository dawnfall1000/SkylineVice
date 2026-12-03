"""Local Vulkan capture export, executed by qrenderdoc --python."""

import json
import math
import os
from pathlib import Path
import struct


MAX_BUFFER_BYTES = 16 * 1024 * 1024
MAX_IMAGE_PIXELS = 4096 * 4096
MAX_MESH_VERTICES = 65536
MAX_HISTORY_ROWS = 4096
MAX_DISASSEMBLY_BYTES = 4 * 1024 * 1024
MAX_JOB_DISASSEMBLY_BYTES = 32 * 1024 * 1024
MAX_REQUESTS = 32


class Unsupported(Exception):
    pass


def integer(obj, field, minimum, maximum, default=None):
    value = obj.get(field, default)
    if type(value) is not int or not minimum <= value <= maximum:
        raise ValueError("{} must be an integer in [{}, {}]".format(field, minimum, maximum))
    return value


def write_json(path, data):
    with path.open("x", encoding="utf-8") as file:
        json.dump(data, file, ensure_ascii=True, indent=2, allow_nan=False)
        file.write("\n")


def finite(values):
    return [v if math.isfinite(v) else None for v in values]


def fields(obj, names):
    return {name: getattr(obj, name) for name in names.split()}


def signature(parameters):
    return [
        dict(fields(p, "varName semanticName semanticIndex regIndex compCount"),
             type=str(p.varType), systemValue=str(p.systemValue))
        for p in parameters
    ]


def actions_in_order(roots):
    stack = [(None, iter(roots))]
    while stack:
        parent, siblings = stack[-1]
        action = next(siblings, None)
        if action is None:
            stack.pop()
        else:
            yield parent, action
            if action.children:
                stack.append((action.eventId, iter(action.children)))


def clip_positions(data, count, stride):
    return [finite(struct.unpack_from("<4f", data, row * stride)) for row in range(count)]


class Exporter:
    def __init__(self, rd, controller, output):
        self.rd = rd
        self.controller = controller
        self.output = output
        self.null = rd.ResourceId.Null()
        self.actions = {action.eventId: (parent, action)
                        for parent, action in actions_in_order(controller.GetRootActions())}
        self.textures = {str(t.resourceId): t for t in controller.GetTextures()}
        self.buffers = {str(b.resourceId): b for b in controller.GetBuffers()}
        self.properties = controller.GetAPIProperties()
        self.disassembly_bytes = 0

    def manifest(self, limit):
        frame = self.controller.GetFrameInfo()
        structured = self.controller.GetStructuredFile()
        remaining = limit
        rows = []
        # Action records and their constituent API events share a single budget.
        for parent, action in self.actions.values():
            if remaining == 0:
                break
            events = action.events
            embedded = events[:remaining - 1]
            remaining -= 1 + len(embedded)
            rows.append(dict(
                fields(action, "eventId actionId numIndices numInstances"),
                parentEventId=parent, name=action.GetName(structured), flags=str(action.flags),
                copySource=str(action.copySource), copyDestination=str(action.copyDestination),
                dispatchDimension=list(action.dispatchDimension),
                outputs=[str(resource) for resource in action.outputs], depthOut=str(action.depthOut),
                apiEventCount=len(events),
                apiEvents=[dict(fields(e, "eventId chunkIndex"),
                                name=structured.chunks[e.chunkIndex].name
                                if e.chunkIndex < len(structured.chunks) else None)
                           for e in embedded],
            ))
        textures = list(self.textures.values())
        buffers = list(self.buffers.values())
        write_json(self.output / "manifest.json", {
            "schema": 1,
            "renderdoc": self.rd.GetVersionString(),
            "frame": fields(frame, "frameNumber captureTime compressedFileSize uncompressedFileSize"),
            "api": str(self.properties.pipelineType),
            "localRenderer": str(self.properties.localRenderer),
            "pixelHistorySupported": self.properties.pixelHistory,
            "actionCount": len(self.actions),
            "eventRowsTruncated": (
                len(rows) < len(self.actions) or
                any(len(row["apiEvents"]) != row["apiEventCount"] for row in rows)
            ),
            "actions": rows,
            "textureCount": len(textures),
            "textures": [
                dict(fields(t, "width height depth arraysize mips msSamp byteSize"),
                     id=str(t.resourceId), format=t.format.Name(), componentType=str(t.format.compType))
                for t in textures[:limit]
            ],
            "bufferCount": len(buffers),
            "buffers": [{"id": str(b.resourceId), "length": b.length} for b in buffers[:limit]],
        })

    @staticmethod
    def attachment(descriptor):
        return dict(fields(descriptor, "firstMip firstSlice numMips numSlices"),
                    resource=str(descriptor.resource), view=str(descriptor.view),
                    format=descriptor.format.Name())

    def pipeline(self, pipe, request, stem):
        rd = self.rd
        stages = []
        graphics = pipe.GetGraphicsPipelineObject()
        compute = pipe.GetComputePipelineObject()
        disassemble = request.get("disassembly", False)
        if type(disassemble) is not bool and not (isinstance(disassemble, str) and disassemble):
            raise ValueError("disassembly must be a boolean or the name of a RenderDoc target")
        for name in ("Vertex", "Hull", "Domain", "Geometry", "Pixel", "Compute", "Task", "Mesh"):
            stage = getattr(rd.ShaderStage, name)
            shader = pipe.GetShader(stage)
            if shader == self.null:
                continue
            reflection = pipe.GetShaderReflection(stage)
            row = {"stage": name, "shader": str(shader), "entryPoint": pipe.GetShaderEntryPoint(stage)}
            stages.append(row)
            if reflection is None:
                row["reflection"] = "unavailable"
                continue
            row.update(
                encoding=str(reflection.encoding),
                inputSignature=signature(reflection.inputSignature),
                outputSignature=signature(reflection.outputSignature),
                dispatchThreadsDimension=list(reflection.dispatchThreadsDimension),
                bindings={key: [binding.name for binding in getattr(reflection, key)]
                          for key in ("constantBlocks", "readOnlyResources", "readWriteResources", "samplers")},
            )
            pipeline = compute if name == "Compute" else graphics
            targets = list(self.controller.GetDisassemblyTargets(pipeline != self.null))
            row["disassemblyTargets"] = targets
            if disassemble:
                row["disassembly"] = []
                selected = targets[:8] if disassemble is True else [disassemble]
                for index, target in enumerate(selected):
                    entry = {"target": target}
                    row["disassembly"].append(entry)
                    if target not in targets:
                        entry["status"] = "unavailable"
                        continue
                    if self.disassembly_bytes >= MAX_JOB_DISASSEMBLY_BYTES:
                        entry["status"] = "size_limit"
                        continue
                    try:
                        data = self.controller.DisassembleShader(pipeline, reflection, target).encode("utf-8")
                    except RuntimeError:
                        entry["status"] = "unavailable"
                        continue
                    if not data or len(data) > min(MAX_DISASSEMBLY_BYTES,
                                                  MAX_JOB_DISASSEMBLY_BYTES - self.disassembly_bytes):
                        entry["status"] = "unavailable" if not data else "size_limit"
                        continue
                    # The API returns either disassembly or its diagnostic as text.
                    name_on_disk = "{}-{}-{}.txt".format(stem, name.lower(), index)
                    (self.output / name_on_disk).write_bytes(data)
                    self.disassembly_bytes += len(data)
                    entry.update(status="renderdoc_text", file=name_on_disk)

        vertex_buffers = [
            dict(fields(b, "byteOffset byteSize byteStride"), resource=str(b.resourceId))
            for b in pipe.GetVBuffers()
        ]
        return {
            "graphicsPipeline": str(graphics),
            "computePipeline": str(compute),
            "topology": str(pipe.GetPrimitiveTopology()),
            "viewport0": fields(pipe.GetViewport(0), "enabled x y width height minDepth maxDepth"),
            "scissor0": fields(pipe.GetScissor(0), "enabled x y width height"),
            "vertexBuffers": vertex_buffers,
            "vertexInputs": [
                dict(fields(a, "name vertexBuffer byteOffset perInstance instanceRate used"),
                     format=a.format.Name())
                for a in pipe.GetVertexInputs()
            ],
            "colorAttachments": [self.attachment(d) for d in pipe.GetOutputTargets()],
            "depthAttachment": self.attachment(pipe.GetDepthTarget()),
            "stages": stages,
        }

    def texture_selection(self, pipe, request, present_resource=None):
        resource = request.get("resource", present_resource)
        mip = layer = 0
        if "attachment" in request:
            if resource is not None:
                raise ValueError("choose a resource or an attachment")
            if request["attachment"] == "depth":
                desc = pipe.GetDepthTarget()
            else:
                targets = pipe.GetOutputTargets()
                index = integer(request, "attachment", 0, 31)
                if index >= len(targets):
                    raise Unsupported("color attachment slot is unavailable at this event")
                desc = targets[index]
            resource, mip, layer = str(desc.resource), desc.firstMip, desc.firstSlice
        if not isinstance(resource, str):
            raise ValueError("specify resource or attachment")
        texture = self.textures.get(resource)
        if texture is None:
            raise Unsupported("no replayable image for the selected resource or attachment")
        if texture.depth != 1 or texture.dimension != 2:
            raise Unsupported("image and pixel requests support 2D textures and 2D array layers")
        selection = {
            "resource": resource,
            "mip": integer(request, "mip", 0, texture.mips - 1, mip),
            "slice": integer(request, "slice", 0, texture.arraysize - 1, layer),
            "sample": integer(request, "sample", 0, max(0, texture.msSamp - 1), 0),
        }
        selection.update(width=max(1, texture.width >> selection["mip"]),
                         height=max(1, texture.height >> selection["mip"]),
                         format=texture.format.Name())
        return texture, selection

    def image(self, texture, selection, stem):
        if selection["width"] * selection["height"] > MAX_IMAGE_PIXELS:
            raise Unsupported("selected image exceeds the pixel limit")
        rd = self.rd
        save = rd.TextureSave()
        save.resourceId = texture.resourceId
        save.destType = rd.FileType.PNG
        save.mip = selection["mip"]
        save.slice.sliceIndex = selection["slice"]
        save.sample.sampleIndex = selection["sample"]
        path = self.output / (stem + ".png")
        result = self.controller.SaveTexture(save, str(path))
        if not result.OK():
            path.unlink(missing_ok=True)
            raise Unsupported("RenderDoc could not export this image ({})".format(result.code))
        return dict(selection, file=path.name)

    def buffer(self, request, stem):
        resource = request.get("resource")
        if not isinstance(resource, str):
            raise ValueError("buffer requires a resource ID from the manifest")
        buffer = self.buffers.get(resource)
        if buffer is None:
            raise Unsupported("resource is absent from the capture's buffer list")
        offset = integer(request, "offset", 0, buffer.length - 1, 0)
        length = integer(request, "length", 1, min(buffer.length - offset, MAX_BUFFER_BYTES))
        data = self.controller.GetBufferData(buffer.resourceId, offset, length)
        if len(data) != length:
            raise Unsupported("RenderDoc returned incomplete buffer data")
        path = self.output / (stem + ".bin")
        path.write_bytes(data)
        return {"resource": resource, "offset": offset, "length": length, "file": path.name}

    def mesh(self, action, pipe, request, stem):
        rd = self.rd
        if not action.flags & rd.ActionFlags.Drawcall or action.flags & rd.ActionFlags.Indexed:
            raise Unsupported("mesh export requires a non-indexed vertex draw")
        instance = integer(request, "instance", 0, max(0, action.numInstances - 1), 0)
        view = integer(request, "view", 0, max(0, pipe.MultiviewBroadcastCount() - 1), 0)
        mesh = self.controller.GetPostVSData(instance, view, rd.MeshDataStage.VSOut)
        if mesh.vertexResourceId == self.null or not mesh.numIndices or not mesh.vertexByteStride:
            raise Unsupported("RenderDoc did not supply post-vertex-shader data")
        if mesh.indexResourceId != self.null:
            raise Unsupported("RenderDoc returned indexed post-VS output")
        length = mesh.numIndices * mesh.vertexByteStride
        if mesh.numIndices > MAX_MESH_VERTICES or length > min(MAX_BUFFER_BYTES, mesh.vertexByteSize):
            raise Unsupported("post-VS data exceeds the export limit or reported byte range")
        data = self.controller.GetBufferData(mesh.vertexResourceId, mesh.vertexByteOffset, length)
        if len(data) != length:
            raise Unsupported("RenderDoc returned incomplete post-VS data")
        path = self.output / (stem + ".bin")
        path.write_bytes(data)
        row = dict(
            fields(mesh, "vertexByteOffset vertexByteStride unproject flipY"),
            vertexCount=mesh.numIndices, topology=str(mesh.topology),
            positionFormat=mesh.format.Name(), instance=instance, view=view, file=path.name,
        )
        if mesh.unproject and mesh.format.Name() == "R32G32B32A32_FLOAT" and mesh.vertexByteStride >= 16:
            row["clipPositions"] = clip_positions(data, mesh.numIndices, mesh.vertexByteStride)
        else:
            row["clipPositionsStatus"] = "unavailable for the reported layout"
        return row

    def pixel(self, texture, selection, request):
        if not self.properties.pixelHistory:
            raise Unsupported("the local replay driver reports no pixel-history support")
        rd = self.rd
        x = integer(request, "x", 0, selection["width"] - 1)
        y = integer(request, "y", 0, selection["height"] - 1)
        max_rows = integer(request, "maxRows", 1, MAX_HISTORY_ROWS, 256)
        sub = rd.Subresource()
        sub.mip, sub.slice, sub.sample = selection["mip"], selection["slice"], selection["sample"]
        component = {rd.CompType.UInt: "uintValue", rd.CompType.SInt: "intValue"}.get(
            texture.format.compType, "floatValue"
        )

        def value(mod):
            if not mod.IsValid():
                return None
            return {"color": finite(getattr(mod.col, component)), "depth": finite([mod.depth])[0],
                    "stencil": mod.stencil}

        history = self.controller.PixelHistory(texture.resourceId, x, y, sub, rd.CompType.Typeless)
        return dict(
            selection, x=x, y=y, count=len(history), truncated=len(history) > max_rows,
            colorRepresentation=component, modifications=[
                dict(fields(m, "eventId fragIndex primitiveID directShaderWrite "
                               "backfaceCulled depthBoundsFailed depthClipped depthTestFailed "
                               "predicationSkipped sampleMasked scissorClipped shaderDiscarded "
                               "stencilTestFailed unboundPS viewClipped"),
                     passed=m.Passed(), before=value(m.preMod), shaderOutput=value(m.shaderOut),
                     after=value(m.postMod))
                for m in history[:max_rows]
            ],
        )

    def export(self, request, index):
        operation = request["op"]
        stem = "{:02d}-{}".format(index, operation)
        if operation == "frame" and "event" not in request:
            present = [event for event, (_, action) in self.actions.items()
                       if action.flags & self.rd.ActionFlags.Present
                       and action.copyDestination != self.null]
            if not present:
                raise Unsupported("no presented image in the capture; choose an attachment or resource")
            event = present[-1]
        else:
            event = integer(request, "event", 1, (1 << 32) - 1)
        if event not in self.actions:
            raise ValueError("event must identify an action in manifest.json")
        action = self.actions[event][1]
        self.controller.SetFrameEvent(event, False)
        pipe = self.controller.GetPipelineState()
        if operation == "pipeline":
            if action.flags & self.rd.ActionFlags.DispatchRay:
                raise Unsupported("RenderDoc 1.46 does not expose Vulkan ray pipelines or shader groups")
            data = self.pipeline(pipe, request, stem)
        elif operation == "buffer":
            data = self.buffer(request, stem)
        elif operation == "mesh":
            data = self.mesh(action, pipe, request, stem)
        else:
            present_resource = None
            if operation == "frame":
                if not action.flags & self.rd.ActionFlags.Present:
                    raise ValueError("frame event must be a Present action")
                present_resource = str(action.copyDestination)
            texture, selection = self.texture_selection(pipe, request, present_resource)
            data = (self.pixel(texture, selection, request) if operation == "pixel"
                    else self.image(texture, selection, stem))
        path = self.output / (stem + ".json")
        write_json(path, dict(data, operation=operation, event=event))
        return {"status": "ok", "event": event, "file": path.name}


IMAGE_FIELDS = "resource attachment mip slice sample"
REQUEST_FIELDS = {
    "pipeline": "event disassembly",
    "frame": "event mip slice sample",
    "image": "event " + IMAGE_FIELDS,
    "buffer": "event resource offset length",
    "mesh": "event instance view",
    "pixel": "event x y maxRows " + IMAGE_FIELDS,
}


def run(rd, capture_path, output, config):
    cap = rd.OpenCaptureFile()
    controller = None
    try:
        opened = cap.OpenFile(str(capture_path), "rdc", None)
        if not opened.OK():
            raise ValueError("capture open failed ({})".format(opened.code))
        if cap.LocalReplaySupport() != rd.ReplaySupport.Supported:
            raise Unsupported("RenderDoc reports no supported local replay for this capture")
        opened, controller = cap.OpenCapture(rd.ReplayOptions(), None)
        if not opened.OK():
            raise ValueError("replay open failed ({})".format(opened.code))
        export = Exporter(rd, controller, output)
        if export.properties.pipelineType != rd.GraphicsAPI.Vulkan:
            raise Unsupported("this exporter requires a Vulkan capture")
        export.manifest(integer(config, "manifestLimit", 1, 100000, 10000))
        requests = config.get("requests", [])
        if not isinstance(requests, list) or len(requests) > MAX_REQUESTS:
            raise ValueError("requests must be an array of at most 32 objects")
        results = []
        for i, request in enumerate(requests):
            operation = request.get("op") if isinstance(request, dict) else None
            result = {"index": i}
            try:
                if not isinstance(operation, str) or operation not in REQUEST_FIELDS:
                    raise ValueError("unknown or missing request operation")
                result["operation"] = operation
                if request.keys() - (set(REQUEST_FIELDS[operation].split()) | {"op"}):
                    raise ValueError("request contains fields outside its operation schema")
                result.update(export.export(request, i))
            except Unsupported as exc:
                result.update(status="unsupported", message=str(exc))
            except ValueError as exc:
                result.update(status="error", message=str(exc))
            except (RuntimeError, TypeError, OverflowError) as exc:
                result.update(status="error", message="Replay operation failed ({})".format(type(exc).__name__))
            results.append(result)
        return results
    finally:
        if controller is not None:
            controller.Shutdown()
        cap.Shutdown()


def main():
    import renderdoc as rd

    repo = Path(os.environ["SKYLINEVICE_REPLAY_REPO"]).resolve()
    target = (repo / "target").resolve()
    job = Path(os.environ["SKYLINEVICE_REPLAY_JOB"]).resolve()
    output = job.parent
    if target.parent != repo or target not in output.parents or output.drive.startswith("\\"):
        return 2
    try:
        config = json.loads(job.read_text(encoding="utf-8-sig"))
        capture = Path(config.pop("capture")).resolve(strict=True)
        if target not in capture.parents or capture.suffix.lower() != ".rdc":
            raise ValueError("capture must be an .rdc under the repository target directory")
        if config.keys() - {"manifestLimit", "requests"}:
            raise ValueError("job contains unknown fields")
        results = run(rd, capture, output, config)
        status = "error" if any(r["status"] == "error" for r in results) else "ok"
        write_json(output / "result.json", {"status": status, "requests": results})
        return 2 if status == "error" else 0
    except Unsupported as exc:
        write_json(output / "result.json", {"status": "unsupported", "message": str(exc)})
        return 3
    except Exception as exc:
        message = str(exc) if type(exc) is ValueError else type(exc).__name__
        write_json(output / "result.json", {"status": "error", "message": message})
        return 2


if __name__ == "__main__":
    # qrenderdoc runs --python before opening its UI. Close the replay and its
    # files above, then exit the host to leave no interactive process behind.
    os._exit(main())
