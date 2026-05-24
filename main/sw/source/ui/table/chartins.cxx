/**************************************************************
 *
 * Licensed to the Apache Software Foundation (ASF) under one
 * or more contributor license agreements.  See the NOTICE file
 * distributed with this work for additional information
 * regarding copyright ownership.  The ASF licenses this file
 * to you under the Apache License, Version 2.0 (the
 * "License"); you may not use this file except in compliance
 * with the License.  You may obtain a copy of the License at
 *
 *   http://www.apache.org/licenses/LICENSE-2.0
 *
 * Unless required by applicable law or agreed to in writing,
 * software distributed under the License is distributed on an
 * "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 * KIND, either express or implied.  See the License for the
 * specific language governing permissions and limitations
 * under the License.
 *
 *************************************************************/

// MARKER(update_precomp.py): autogen include statement, do not remove
#include "precompiled_sw.hxx"

#include <sfx2/viewfrm.hxx>
#include <vcl/msgbox.hxx>
#include <sfx2/dispatch.hxx>
#include <sfx2/basedlgs.hxx>
#include <IDocumentUndoRedo.hxx>

#include <sfx2/app.hxx>
#include <swtypes.hxx>
#include <swmodule.hxx>
#include <wrtsh.hxx>
#include <docsh.hxx>
#include <view.hxx>
#include <chartins.hxx>
#include <tablemgr.hxx>
#include <frmfmt.hxx>
#include <swtable.hxx>
#include <tblsel.hxx>
#include <unochart.hxx>
#include <autoedit.hxx>
#include <doc.hxx>

#include <edtwin.hxx>

#include <cmdid.h>
#include <chartins.hrc>
#include <anchoredobject.hxx>

#include <sot/clsids.hxx>

#include <cppuhelper/bootstrap.hxx>
#include <cppuhelper/component_context.hxx>
#include <comphelper/processfactory.hxx>
#include <com/sun/star/chart2/data/XDataProvider.hpp>
#include <com/sun/star/chart2/data/XDataReceiver.hpp>
#include <com/sun/star/chart/ChartDataRowSource.hpp>
#include <com/sun/star/frame/XComponentLoader.hpp>
#include <com/sun/star/lang/XInitialization.hpp>
#include <com/sun/star/ui/dialogs/XExecutableDialog.hpp>
#include <com/sun/star/ui/dialogs/ExecutableDialogResults.hpp>
#include <com/sun/star/util/XNumberFormatsSupplier.hpp>

using namespace ::com::sun::star;
using namespace ::com::sun::star::uno;
using ::rtl::OUString;

Point SwGetChartDialogPos( const Window *pParentWin, const Size& rDialogSize, const Rectangle& rLogicChart )
{
	// !! positioning code according to specs; similar to Calc fuins2.cxx

	Point aRet;

	DBG_ASSERT( pParentWin, "Window not found" );
	if (pParentWin)
	{
		Rectangle aObjPixel = pParentWin->LogicToPixel( rLogicChart, pParentWin->GetMapMode() );
		Rectangle aObjAbs( pParentWin->OutputToAbsoluteScreenPixel( aObjPixel.TopLeft() ),
						   pParentWin->OutputToAbsoluteScreenPixel( aObjPixel.BottomRight() ) );

		Rectangle aDesktop = pParentWin->GetDesktopRectPixel();
		Size aSpace = pParentWin->LogicToPixel( Size( 8, 12 ), MAP_APPFONT );

		sal_Bool bLayoutRTL = ::GetActiveView()->GetWrtShell().IsTableRightToLeft();
		bool bCenterHor = false;

		if ( aDesktop.Bottom() - aObjAbs.Bottom() >= rDialogSize.Height() + aSpace.Height() )
		{
			// first preference: below the chart
			aRet.Y() = aObjAbs.Bottom() + aSpace.Height();
			bCenterHor = true;
		}
		else if ( aObjAbs.Top() - aDesktop.Top() >= rDialogSize.Height() + aSpace.Height() )
		{
			// second preference: above the chart
			aRet.Y() = aObjAbs.Top() - rDialogSize.Height() - aSpace.Height();
			bCenterHor = true;
		}
		else
		{
			bool bFitLeft = ( aObjAbs.Left() - aDesktop.Left() >= rDialogSize.Width() + aSpace.Width() );
			bool bFitRight = ( aDesktop.Right() - aObjAbs.Right() >= rDialogSize.Width() + aSpace.Width() );

			if ( bFitLeft || bFitRight )
			{
				// if both fit, prefer right in RTL mode, left otherwise
				bool bPutRight = bFitRight && ( bLayoutRTL || !bFitLeft );
				if ( bPutRight )
					aRet.X() = aObjAbs.Right() + aSpace.Width();
				else
					aRet.X() = aObjAbs.Left() - rDialogSize.Width() - aSpace.Width();

				// center vertically
				aRet.Y() = aObjAbs.Top() + ( aObjAbs.GetHeight() - rDialogSize.Height() ) / 2;
			}
			else
			{
				// doesn't fit on any edge - put at the bottom of the screen
				aRet.Y() = aDesktop.Bottom() - rDialogSize.Height();
				bCenterHor = true;
			}
		}
		if ( bCenterHor )
			aRet.X() = aObjAbs.Left() + ( aObjAbs.GetWidth() - rDialogSize.Width() ) / 2;

		// limit to screen (centering might lead to invalid positions)
		if ( aRet.X() + rDialogSize.Width() - 1 > aDesktop.Right() )
			aRet.X() = aDesktop.Right() - rDialogSize.Width() + 1;
		if ( aRet.X() < aDesktop.Left() )
			aRet.X() = aDesktop.Left();
		if ( aRet.Y() + rDialogSize.Height() - 1 > aDesktop.Bottom() )
			aRet.Y() = aDesktop.Bottom() - rDialogSize.Height() + 1;
		if ( aRet.Y() < aDesktop.Top() )
			aRet.Y() = aDesktop.Top();
	}

	return aRet;
}

/*------------------------------------------------------------------------
 Description:
------------------------------------------------------------------------*/

/* vim: set noet sw=4 ts=4: */
