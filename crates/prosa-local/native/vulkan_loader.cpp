// O ggml-vulkan chama quatro funções da biblioteca do Vulkan pelo nome. Defini-las aqui, buscando
// a biblioteca só na hora de usar, evita que o Prosa deixe de abrir onde ela não existe.
#include <vulkan/vulkan.h>

#include <initializer_list>

#ifdef _WIN32
#    define WIN32_LEAN_AND_MEAN
#    include <windows.h>
#else
#    include <dlfcn.h>
#endif

static PFN_vkGetInstanceProcAddr loader() {
    static PFN_vkGetInstanceProcAddr found = []() -> PFN_vkGetInstanceProcAddr {
#ifdef _WIN32
        // Só da pasta do sistema: uma DLL largada ao lado do instalador não pode tomar o lugar.
        HMODULE lib = LoadLibraryExW(L"vulkan-1.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);
        return lib ? (PFN_vkGetInstanceProcAddr) (void *) GetProcAddress(lib, "vkGetInstanceProcAddr") : nullptr;
#else
        void * lib = nullptr;
        for (const char * name : {"libvulkan.so.1", "libvulkan.so"}) {
            if ((lib = dlopen(name, RTLD_NOW | RTLD_LOCAL))) break;
        }
        return lib ? (PFN_vkGetInstanceProcAddr) dlsym(lib, "vkGetInstanceProcAddr") : nullptr;
#endif
    }();
    return found;
}

// A última instância vista: o ggml cria uma só.
static VkInstance current = VK_NULL_HANDLE;

extern "C" {

VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL vkGetInstanceProcAddr(VkInstance instance, const char * name) {
    if (instance) current = instance;
    // Nulo aqui faz o ggml desistir do Vulkan com um erro que ele mesmo trata.
    return loader() ? loader()(instance, name) : nullptr;
}

VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL vkGetDeviceProcAddr(VkDevice device, const char * name) {
    static auto f = (PFN_vkGetDeviceProcAddr) vkGetInstanceProcAddr(current, "vkGetDeviceProcAddr");
    return f ? f(device, name) : nullptr;
}

VKAPI_ATTR void VKAPI_CALL vkGetPhysicalDeviceFeatures2(VkPhysicalDevice device, VkPhysicalDeviceFeatures2 * out) {
    static auto f = (PFN_vkGetPhysicalDeviceFeatures2) vkGetInstanceProcAddr(current, "vkGetPhysicalDeviceFeatures2");
    if (f) f(device, out);
}

VKAPI_ATTR void VKAPI_CALL vkCmdCopyBuffer(VkCommandBuffer cmd, VkBuffer src, VkBuffer dst, uint32_t n, const VkBufferCopy * regions) {
    static auto f = (PFN_vkCmdCopyBuffer) vkGetInstanceProcAddr(current, "vkCmdCopyBuffer");
    if (f) f(cmd, src, dst, n, regions);
}

}
