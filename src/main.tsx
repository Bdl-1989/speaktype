import React from 'react'
import ReactDOM from 'react-dom/client'
import App from './App'
import { ErrorBoundary } from './components/ErrorBoundary'
import './i18n'
import './styles/globals.css'

const isCapsuleWindow = window.location.hash === '#capsule'
document.documentElement.classList.toggle('capsule-window', isCapsuleWindow)
document.body.classList.toggle('capsule-window', isCapsuleWindow)

ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </React.StrictMode>,
)
