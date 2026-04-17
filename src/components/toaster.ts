type ToastType = 'success' | 'error' | 'info'

type ToastFn = ((text: string, type?: ToastType) => void) & {
  success: (text: string) => void
  error: (text: string) => void
}

let addToast: (text: string, type?: ToastType) => void = () => {}

const toastImpl = ((text: string, type: ToastType = 'info') => {
  addToast(text, type)
}) as ToastFn

toastImpl.success = (text: string) => toastImpl(text, 'success')
toastImpl.error = (text: string) => toastImpl(text, 'error')

export function registerToastHandler(handler: typeof addToast) {
  addToast = handler
}

export function clearToastHandler() {
  addToast = () => {}
}

export { toastImpl as toast }
