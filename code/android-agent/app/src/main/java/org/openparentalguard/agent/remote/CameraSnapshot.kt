package org.openparentalguard.agent.remote

import android.content.Context
import android.content.pm.PackageManager
import android.graphics.ImageFormat
import android.hardware.camera2.CameraAccessException
import android.hardware.camera2.CameraCaptureSession
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraDevice
import android.hardware.camera2.CameraManager
import android.media.ImageReader
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * One JPEG still from the front or back camera.
 *
 * The caller must hold the camera foreground-service type while this runs.
 * Returns null without permission, without a camera, or on timeout/error.
 */
object CameraSnapshot {
    private const val TAG = "CameraSnapshot"
    private const val WIDTH = 960
    private const val HEIGHT = 720
    private const val TIMEOUT_S = 8L

    fun capture(context: Context, front: Boolean): ByteArray? {
        if (context.checkSelfPermission(android.Manifest.permission.CAMERA) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            return null
        }
        val manager = context.getSystemService(Context.CAMERA_SERVICE) as CameraManager
        val cameraId = try {
            manager.cameraIdList.firstOrNull { id ->
                manager.getCameraCharacteristics(id).get(CameraCharacteristics.LENS_FACING) ==
                    if (front) CameraCharacteristics.LENS_FACING_FRONT
                    else CameraCharacteristics.LENS_FACING_BACK
            }
        } catch (e: CameraAccessException) {
            null
        } ?: return null

        val thread = HandlerThread("opg-camera").also { it.start() }
        val handler = Handler(thread.looper)
        val reader = ImageReader.newInstance(WIDTH, HEIGHT, ImageFormat.JPEG, 1)
        val latch = CountDownLatch(1)
        var result: ByteArray? = null
        var device: CameraDevice? = null
        var session: CameraCaptureSession? = null

        reader.setOnImageAvailableListener({ r ->
            r.acquireLatestImage()?.use { image ->
                val buffer = image.planes[0].buffer
                result = ByteArray(buffer.remaining()).also { buffer.get(it) }
            }
            latch.countDown()
        }, handler)

        try {
            manager.openCamera(cameraId, object : CameraDevice.StateCallback() {
                override fun onOpened(camera: CameraDevice) {
                    device = camera
                    val surface = reader.surface
                    camera.createCaptureSession(
                        listOf(surface),
                        object : CameraCaptureSession.StateCallback() {
                            override fun onConfigured(configured: CameraCaptureSession) {
                                session = configured
                                val request =
                                    camera.createCaptureRequest(CameraDevice.TEMPLATE_STILL_CAPTURE)
                                        .apply {
                                            addTarget(surface)
                                            set(
                                                android.hardware.camera2.CaptureRequest.CONTROL_AF_MODE,
                                                android.hardware.camera2.CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE,
                                            )
                                        }.build()
                                configured.capture(request, null, handler)
                            }

                            override fun onConfigureFailed(failed: CameraCaptureSession) {
                                latch.countDown()
                            }
                        },
                        handler,
                    )
                }

                override fun onDisconnected(camera: CameraDevice) {
                    latch.countDown()
                }

                override fun onError(camera: CameraDevice, error: Int) {
                    Log.w(TAG, "Camera error $error")
                    latch.countDown()
                }
            }, handler)
        } catch (e: SecurityException) {
            latch.countDown()
        } catch (e: CameraAccessException) {
            latch.countDown()
        }

        latch.await(TIMEOUT_S, TimeUnit.SECONDS)
        try {
            session?.close()
        } catch (e: Exception) {
            // already closed
        }
        device?.close()
        reader.close()
        thread.quitSafely()
        return result
    }
}
