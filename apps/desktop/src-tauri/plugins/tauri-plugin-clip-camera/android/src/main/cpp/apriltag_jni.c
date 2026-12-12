// The station cards (AprilTag tag16h5, exact reads only) for CaveCAD's Android clip recorder: the same detector settings
// as the iOS CardDetector (apps/station-cards). Gives 13 floats per detection: id, hamming, decision margin, centre x, y, then the four
// corners x, y in the detector's order, in image pixels.
#include <jni.h>
#include <stdlib.h>
#include "apriltag.h"
#include "tag16h5.h"
#include "common/image_u8.h"

static apriltag_detector_t *td = NULL;
static apriltag_family_t *tf = NULL;

JNIEXPORT jfloatArray JNICALL Java_app_cavecad_clipcamera_CardFinder_detect(JNIEnv *env, jclass cls, jbyteArray grey, jint w, jint h) {
    if (!td) {
        tf = tag16h5_create();
        td = apriltag_detector_create();
        apriltag_detector_add_family_bits(td, tf, 0);
        td->quad_decimate = 1.0f;
        td->nthreads = 2;
        td->refine_edges = 1;
    }
    jbyte *px = (*env)->GetByteArrayElements(env, grey, NULL);
    image_u8_t im = {.width = w, .height = h, .stride = w, .buf = (uint8_t *)px};
    zarray_t *dets = apriltag_detector_detect(td, &im);
    int n = zarray_size(dets);
    float *buf = malloc(sizeof(float) * 13 * (n > 0 ? n : 1));
    for (int i = 0; i < n; i++) {
        apriltag_detection_t *d;
        zarray_get(dets, i, &d);
        float *o = buf + i * 13;
        o[0] = d->id; o[1] = d->hamming; o[2] = d->decision_margin; o[3] = d->c[0]; o[4] = d->c[1];
        for (int k = 0; k < 4; k++) { o[5 + 2 * k] = d->p[k][0]; o[6 + 2 * k] = d->p[k][1]; }
    }
    jfloatArray out = (*env)->NewFloatArray(env, n * 13);
    (*env)->SetFloatArrayRegion(env, out, 0, n * 13, buf);
    free(buf);
    apriltag_detections_destroy(dets);
    (*env)->ReleaseByteArrayElements(env, grey, px, JNI_ABORT);
    return out;
}
