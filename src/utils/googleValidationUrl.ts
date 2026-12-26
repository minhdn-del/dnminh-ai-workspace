/**
 * Adds the target account to a Google link (authuser / login_hint / Email),
 * so another account signed in to the browser is not used by mistake.
 */
export function formatGoogleValidationUrl(url: string, email?: string | null): string {
  if (!url || !email) return url
  const trimmedEmail = email.trim()
  if (!trimmedEmail) return url

  try {
    const u = new URL(url)
    const hostname = u.hostname.toLowerCase()
    const isGoogleHost =
      hostname === 'accounts.google.com' ||
      hostname === 'google.com' ||
      hostname.endsWith('.google.com')

    if (!isGoogleHost) {
      return url
    }

    // Without authuser, or with an index such as 0, use the target email
    const existingAuthUser = u.searchParams.get('authuser')
    if (!existingAuthUser || existingAuthUser.trim() === '' || /^\d+$/.test(existingAuthUser.trim())) {
      u.searchParams.set('authuser', trimmedEmail)
    }
    const existingLoginHint = u.searchParams.get('login_hint')
    if (!existingLoginHint || existingLoginHint.trim() === '') {
      u.searchParams.set('login_hint', trimmedEmail)
    }
    const existingEmail = u.searchParams.get('Email')
    if (!existingEmail || existingEmail.trim() === '') {
      u.searchParams.set('Email', trimmedEmail)
    }
    return u.toString()
  } catch {
    return url
  }
}
